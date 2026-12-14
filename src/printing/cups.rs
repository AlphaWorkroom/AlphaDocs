//! CUPS accepts PDF directly. Keep rendering independent of the spooler.
use super::{Capabilities, DriverOption, Feature, Media, Printer, Settings, Validated};
use crate::model::Paper;
use std::{path::Path, process::Command};

fn run(command: &mut Command) -> Result<String, String> {
    let output = command.env("LC_ALL", "C").output().map_err(|e| {
        format!("CUPS unavailable ({e}). Check your system printer setup or save as PDF.")
    })?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "CUPS could not complete the request. {}",
            error.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn discover() -> Result<Vec<Printer>, String> {
    let printers = run(Command::new("/usr/bin/lpstat").arg("-p"))?;
    let default = run(Command::new("/usr/bin/lpstat").arg("-d")).unwrap_or_default();
    Ok(queues(&printers, &default))
}

fn queues(printers: &str, default: &str) -> Vec<Printer> {
    let default = default.trim().strip_prefix("system default destination: ");
    printers
        .lines()
        .filter_map(|line| {
            let name = line.strip_prefix("printer ")?.split_whitespace().next()?;
            Some(Printer {
                name: name.to_owned(),
                is_default: default == Some(name),
            })
        })
        .collect()
}

fn option(label: String, value: &str, landscape: Option<bool>) -> DriverOption {
    DriverOption {
        label,
        ticket: value.as_bytes().to_vec(),
        landscape,
        monochrome: false,
    }
}

// Only expose media whose dimensions can be determined. Preserve the exact
// driver keyword (including e.g. borderless suffixes) for the job ticket.
fn media_size(keyword: &str) -> Option<[f32; 2]> {
    let key = keyword.split('.').next()?.to_ascii_lowercase();
    let paper = match key.as_str() {
        "letter" | "usletter" => Paper::Letter,
        "legal" | "uslegal" => Paper::Legal,
        "ledger" | "tabloid" | "11x17" => Paper::Tabloid,
        "statement" | "halfletter" => Paper::Statement,
        "executive" => Paper::Executive,
        "folio" => Paper::Folio,
        "a3" => Paper::A3,
        "a4" => Paper::A4,
        "a5" => Paper::A5,
        "isob4" => Paper::B4,
        "isob5" => Paper::B5,
        "b4" | "jisb4" => return Some([729.92, 1031.81]),
        "b5" | "jisb5" => return Some([515.91, 728.50]),
        "a6" => return Some([297.64, 419.53]),
        "4x6" => return Some([288., 432.]),
        "5x7" => return Some([360., 504.]),
        _ => {
            let size = keyword.rsplit('_').next()?;
            let (dims, unit) = size
                .strip_suffix("mm")
                .map(|s| (s, 72. / 25.4))
                .or_else(|| size.strip_suffix("in").map(|s| (s, 72.)))?;
            let (w, h) = dims.split_once('x')?;
            let w = w.parse::<f32>().ok()? * unit;
            let h = h.parse::<f32>().ok()? * unit;
            return ((36.0..=14400.).contains(&w) && (36.0..=14400.).contains(&h))
                .then_some([w.min(h), w.max(h)]);
        }
    };
    let (w, h) = paper.size();
    Some([w, h])
}

fn parse_options(output: &str) -> Capabilities {
    let mut caps = Capabilities {
        max_copies: Some(999),
        ..Default::default()
    };
    // Orientation is imposed in the PDF itself. Do not rotate it again in lp.
    caps.features.push(Feature {
        label: "Orientation".into(),
        options: vec![
            option("Portrait".into(), "", Some(false)),
            option("Landscape".into(), "", Some(true)),
        ],
    });
    for line in output.lines() {
        let Some((label, choices)) = line.split_once(':') else {
            continue;
        };
        let key = label.split('/').next().unwrap_or_default();
        if !matches!(
            key,
            "PageSize" | "media" | "Duplex" | "sides" | "ColorModel" | "print-color-mode"
        ) {
            continue;
        }
        let mut options = vec![];
        for item in choices.split_whitespace() {
            let value = item.trim_start_matches('*');
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            {
                continue;
            }
            if matches!(key, "PageSize" | "media") {
                if let Some(size) = media_size(value) {
                    let media = Media {
                        option: option(value.into(), &format!("media={value}"), None),
                        size,
                    };
                    if item.starts_with('*') {
                        caps.media.insert(0, media)
                    } else {
                        caps.media.push(media)
                    }
                }
                continue;
            }
            let title = match value {
                "DuplexNoTumble" | "two-sided-long-edge" => "Flip on long edge",
                "DuplexTumble" | "two-sided-short-edge" => "Flip on short edge",
                "None" | "one-sided" => "One-sided",
                "RGB" | "CMYK" | "color" => "Colour",
                "Gray" | "Grayscale" | "Black" | "monochrome" => "Grayscale",
                other => other,
            };
            let mut choice = option(title.into(), &format!("{key}={value}"), None);
            choice.monochrome = title == "Grayscale";
            options.push(choice);
        }
        if options.len() > 1 {
            let name = if matches!(key, "Duplex" | "sides") {
                "Double-sided"
            } else {
                "Colour"
            };
            caps.features.push(Feature {
                label: name.into(),
                options,
            });
        }
    }
    caps
}

pub fn capabilities(printer: &str) -> Result<Capabilities, String> {
    let output = run(Command::new("/usr/bin/lpoptions").args(["-p", printer, "-l"]))?;
    Ok(parse_options(&output))
}

fn ticket(caps: &Capabilities, settings: &Settings) -> Result<Validated, String> {
    let mut args = vec!["-n".to_owned(), settings.copies.to_string()];
    let mut monochrome = None;
    let mut paper = false;
    let changed = "Printer options changed. Select the printer again.";
    if !(1..=999).contains(&settings.copies) {
        return Err("Invalid copy count".into());
    }
    for item in &settings.tickets {
        if item.is_empty() {
            continue;
        }
        if caps
            .media
            .iter()
            .any(|m| m.option.ticket == *item && m.size == settings.paper)
        {
            paper = true;
        } else {
            let (feature, option) = caps
                .features
                .iter()
                .find_map(|f| f.options.iter().find(|o| o.ticket == *item).map(|o| (f, o)))
                .ok_or(changed)?;
            if feature.label == "Colour" {
                monochrome = match option.label.as_str() {
                    "Grayscale" | "Colour" => Some(option.monochrome),
                    _ => None,
                };
            }
        }
        args.push("-o".into());
        args.push(String::from_utf8(item.clone()).map_err(|_| changed)?);
    }
    if !paper {
        return Err(changed.into());
    }
    Ok(Validated {
        ticket: serde_json::to_vec(&args).map_err(|e| e.to_string())?,
        area: None,
        monochrome,
    })
}

pub fn validate(printer: &str, settings: &Settings) -> Result<Validated, String> {
    ticket(&capabilities(printer)?, settings)
}

pub fn submit(printer: &str, path: &Path, ticket: Vec<u8>) -> Result<(), String> {
    let args: Vec<String> = serde_json::from_slice(&ticket).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/lp")
        .args(["-d", printer])
        .args(args)
        .arg("--")
        .arg(path))?;
    Ok(())
}

pub fn render_preview(bytes: &[u8], index: usize) -> Result<Vec<u8>, String> {
    use hayro::{
        PixmapSettings, RenderCache, hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
    };
    let pdf =
        Pdf::new(bytes.to_vec()).map_err(|e| format!("Could not open print preview: {e:?}"))?;
    let page = pdf
        .pages()
        .get(index)
        .ok_or("Preview page is out of range")?;
    let (w, h) = page.render_dimensions();
    let scale = (1200.0 / w).min(1800.0 / h);
    if !scale.is_finite() || w * scale < 1. || h * scale < 1. {
        return Err("Invalid preview dimensions".into());
    }
    let image = hayro::render(
        page,
        &RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    image
        .into_png()
        .map_err(|e| format!("Could not encode preview: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn missing_cups_does_not_submit_anything() {
        // Compile the full system command path in Windows CI as well.
        let _ = (discover, capabilities, validate, submit);
        assert!(run(&mut Command::new("missing-alphadocs-cups-test-command")).is_err());
    }
    #[test]
    fn cups_revalidates_media_and_options_before_spooling() {
        let printers = queues(
            "printer Office is idle\nprinter Local disabled",
            "system default destination: Local\n",
        );
        assert_eq!(printers[0].name, "Office");
        assert!(printers[1].is_default);
        let caps = parse_options(
            "PageSize/Media Size: Unknown Letter *A4 iso_a5_148x210mm\nDuplex/Duplex: *None DuplexNoTumble\nColorModel/Color: *RGB Gray",
        );
        assert_eq!(caps.media.len(), 3);
        assert_eq!(caps.media[0].option.label, "A4");
        let settings = Settings {
            paper: caps.media[0].size,
            copies: 2,
            tickets: vec![
                b"media=A4".to_vec(),
                vec![],
                b"Duplex=DuplexNoTumble".to_vec(),
                b"ColorModel=Gray".to_vec(),
            ],
            ..Default::default()
        };
        let job = ticket(&caps, &settings).unwrap();
        assert_eq!(job.monochrome, Some(true));
        let args: Vec<String> = serde_json::from_slice(&job.ticket).unwrap();
        assert_eq!(
            args,
            [
                "-n",
                "2",
                "-o",
                "media=A4",
                "-o",
                "Duplex=DuplexNoTumble",
                "-o",
                "ColorModel=Gray"
            ]
        );
        assert!(ticket(&parse_options("PageSize: Letter"), &settings).is_err());
    }
}
