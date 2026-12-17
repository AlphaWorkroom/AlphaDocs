use super::*;
use crate::collaboration::live::{self, LiveSession};
use crate::collaboration::nearby::{self, Network};
use std::net::IpAddr;
use std::sync::mpsc::{Receiver, TryRecvError};
#[derive(Default)]
pub(super) struct ShareState {
    name: String,
    ip: String,
    networks: Vec<Network>,
    manual: bool,
    invitation: String,
    joining: bool,
    viewer: bool,
    pending: Option<Receiver<Result<LiveSession, String>>>,
    target: Option<(String, u64)>,
    error: String,
    nearby: Option<crate::collaboration::nearby::Nearby>,
}
impl ShareState {
    fn refresh(&mut self, networks: Vec<Network>) {
        self.networks = networks;
        if !self.manual && !self.networks.iter().any(|n| n.ip.to_string() == self.ip) {
            self.ip = self
                .networks
                .first()
                .map(|n| n.ip.to_string())
                .unwrap_or_default();
        }
    }

    fn address(&mut self, host: Option<IpAddr>, discovery: bool) -> Result<IpAddr, String> {
        self.checked_address(nearby::networks(), host, discovery)
    }

    fn checked_address(
        &mut self,
        networks: Vec<Network>,
        host: Option<IpAddr>,
        discovery: bool,
    ) -> Result<IpAddr, String> {
        let selected = self.ip.clone();
        self.refresh(networks);
        let available = |ip: IpAddr| self.networks.iter().any(|n| IpAddr::V4(n.ip) == ip);
        if let Some(ip) = host {
            return available(ip).then_some(ip).ok_or_else(||
                "This session’s address is unavailable for nearby devices. Use Copy invitation or end sharing and start again on Wi-Fi or Ethernet.".into());
        }
        if let Some(active) = &self.nearby {
            return available(active.ip.into()).then_some(active.ip.into()).ok_or_else(||
                "The visible network changed. Stop visibility and select this computer’s current network.".into());
        }
        if self.ip.is_empty() && !self.manual {
            return Err(
                "No private network found. Connect to Wi-Fi or Ethernet and click Refresh.".into(),
            );
        }
        if selected != self.ip {
            return Err("The network changed. Check the new address and try again.".into());
        }
        let ip: IpAddr = self
            .ip
            .trim()
            .parse()
            .map_err(|_| "Enter this computer’s local IPv4 or IPv6 address")?;
        if discovery && !available(ip) {
            return Err("Select this computer’s Wi-Fi or Ethernet network for visibility. Use Copy invitation for a VPN or IPv6.".into());
        }
        if self.manual && !discovery {
            std::net::UdpSocket::bind((ip, 0))
                .map_err(|_| "Use an address assigned to this computer, not the other device.")?;
        }
        Ok(ip)
    }

    fn network_picker(&mut self, ui: &mut Ui) {
        let label = if self.manual {
            "Custom LAN or VPN address".to_owned()
        } else {
            self.networks
                .iter()
                .find(|n| n.ip.to_string() == self.ip)
                .map(|n| n.label.clone())
                .unwrap_or_else(|| "No private network found".into())
        };
        ui.label("This computer’s network");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("share_network")
                .width(ui.available_width() - 90.0)
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for n in &self.networks {
                        let ip = n.ip.to_string();
                        if ui
                            .selectable_label(!self.manual && self.ip == ip, &n.label)
                            .clicked()
                        {
                            self.ip = ip;
                            self.manual = false;
                            self.error.clear();
                        }
                    }
                    if ui
                        .selectable_label(self.manual, "Custom LAN or VPN address")
                        .clicked()
                    {
                        self.manual = true;
                        self.error.clear();
                    }
                });
            if ui.button("Refresh").clicked() {
                self.manual = false;
                self.refresh(nearby::networks());
                self.error.clear();
            }
        });
        if self.manual {
            ui.add(
                egui::TextEdit::singleline(&mut self.ip)
                    .hint_text("This computer’s IP address")
                    .desired_width(f32::INFINITY)
                    .margin(vec2(10.0, 8.0)),
            );
            if self.ip.trim() == "127.0.0.1" {
                ui.label("127.0.0.1 allows testing on this computer only.");
            }
        }
    }
}
impl AlphaDocs {
    pub(super) fn open_sharing(&mut self) {
        if self.home {
            self.sharing.joining = true;
        }
        if self.sharing.nearby.is_none() {
            self.sharing.refresh(nearby::networks());
        }
        self.dialog = Some(Dialog::Share);
    }
    pub(super) fn poll_sharing(&mut self, ctx: &Context) {
        if let Some(error) = self
            .sharing
            .nearby
            .as_ref()
            .and_then(|n| n.state.lock().ok()?.failure.clone())
        {
            self.sharing.nearby = None;
            self.sharing.refresh(nearby::networks());
            self.status = error.clone();
            self.sharing.error = error;
        }
        let result = self.sharing.pending.as_ref().map(|rx| rx.try_recv());
        if let Some(result) = result {
            match result {
                Ok(Ok(session)) => {
                    self.sharing.pending = None;
                    let current = self.sharing.target.as_ref().is_some_and(|(id, rev)| {
                        id == &self.session.editor.doc.id && *rev == self.session.editor.revision
                    });
                    if session.host && !current {
                        self.sharing.error =
                            "Document changed while starting; start sharing again".into();
                    } else {
                        let attached = (|| {
                            if !session.host {
                                let mut replica = session.editor_replica()?;
                                let doc = replica.project(&blank_document("Shared document"))?;
                                if !self.flush() {
                                    return Err("Save the current document before joining".into());
                                }
                                self.load(doc, None);
                            }
                            self.session
                                .editor
                                .attach_collaboration(session.room.clone())?;
                            self.session.viewing = !self.session.editor.collaboration_writable();
                            self.session.collaboration = Some(session);
                            self.status =
                                "Shared session started · changes also save locally".into();
                            Ok::<(), String>(())
                        })();
                        if let Err(e) = attached {
                            self.sharing.error = e;
                        }
                    }
                    self.sharing.invitation.clear();
                    self.sharing.target = None;
                }
                Ok(Err(error)) => {
                    self.sharing.pending = None;
                    self.sharing.error = error;
                    self.sharing.target = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.sharing.pending = None;
                    self.sharing.error = "Sharing worker stopped".into();
                    self.sharing.target = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        fn refresh(session: &mut DocumentSession) {
            session.editor.refresh_collaboration(false);
            if session.collaboration.is_some() && !session.editor.collaboration_writable() {
                session.viewing = true;
            }
        }
        refresh(&mut self.session);
        for tab in &mut self.tabs.tabs {
            if let Some(session) = &mut tab.session {
                refresh(session);
            }
        }
        if self.sharing.pending.is_some()
            || self.sharing.nearby.is_some()
            || self.session.collaboration.is_some()
            || self.tabs.tabs.iter().any(|t| {
                t.session
                    .as_ref()
                    .is_some_and(|s| s.collaboration.is_some())
            })
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    pub(super) fn sharing_dialog(&mut self, ctx: &Context) {
        let p = self.palette;
        let mut close = false;
        let modal=egui::Modal::new(Id::new("sharing_dialog")).frame(Frame::new().fill(p.chrome).corner_radius(24).inner_margin(Margin::same(24))).show(ctx,|ui|{
            ui.set_width(456.0);
            ui.label(RichText::new("Share document").size(24.0));
            ui.add_space(12.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ctx.content_rect().height()-240.0).clamp(180.0,680.0)).show(ui, |ui| {
            if let Some(session)=&self.session.collaboration {
                let host=session.host;
                let(status,peers,local_name)=session.room.lock().map(|r|(r.status.clone(),r.peers.values().filter(|p|p.seen.elapsed()<Duration::from_secs(10)).map(|p|p.presence.name.clone()).collect::<Vec<_>>(),r.local.name.clone())).unwrap_or_else(|_|("Session unavailable".into(),vec![],String::new()));
                ui.label(RichText::new(status).color(p.accent));
                ui.add_space(8.0);
                ui.label(format!("{local_name} (you){}",if host{" · Host"}else{""}));
                for name in peers {ui.label(format!("{name} · Connected"));}
                if host {
                    ui.separator();
                    ui.label("Anyone holding an invitation can use its access until it expires or sharing ends. Send it privately.");
                    ui.horizontal(|ui|{ui.selectable_value(&mut self.sharing.viewer,false,"Can edit");ui.selectable_value(&mut self.sharing.viewer,true,"Can view");});
                    let invite=if self.sharing.viewer{&session.view_invite}else{&session.edit_invite};
                    if let Some(invite)=invite {
                        ui.label(RichText::new(invite.destination()).size(11.0).color(p.muted));
                        if tonal(ui,"Copy invitation",p,true).clicked(){
                            match invite.encode(){Ok(token)=>{ctx.copy_text(token);self.sharing.error="Invitation copied · expires after one hour".into();},Err(e)=>self.sharing.error=e}
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("Direct LAN/VPN only. The host must remain open. No relay, accounts or email delivery.").size(12.0).color(p.muted));
                }else{ui.label("This is a local document copy. Changes synchronize while the host is reachable.");}
                ui.add_space(18.0);
                if ui.button(if host{"End sharing"}else{"Leave session"}).clicked(){
                    self.session.editor.disconnect_collaboration();
                    self.session.collaboration=None;
                    self.session.viewing=false;
                    self.status="Session ended · document retained locally".into();
                    self.sharing.error.clear();
                }
            }else{
                ui.horizontal(|ui|{ui.selectable_value(&mut self.sharing.joining,false,"Share this document");ui.selectable_value(&mut self.sharing.joining,true,"Join a session");});
                ui.add_space(10.0);
                ui.label("Your name (shown beside your cursor)");
                ui.add(egui::TextEdit::singleline(&mut self.sharing.name).hint_text("e.g. Alex").char_limit(40).desired_width(f32::INFINITY).margin(vec2(10.0,8.0)));
                ui.label(RichText::new("Names are chosen by participants; they are not verified accounts.").size(12.0).color(p.muted));
                ui.add_space(12.0);
                let busy=self.sharing.pending.is_some();
                if self.sharing.joining{
                    ui.label("Invitation");
                    ui.add(egui::TextEdit::multiline(&mut self.sharing.invitation).password(false).desired_rows(3).desired_width(f32::INFINITY).char_limit(2048).hint_text("alphadocs://join/…").margin(vec2(10.0,8.0)));
                    if let Ok(invite)=live::Invite::parse(&self.sharing.invitation){ui.label(RichText::new(invite.destination()).size(11.0).color(p.muted));}
                    ui.add_space(12.0);

                }else{
                    ui.label("Encrypted sharing connects directly to this computer. Guests need a reachable LAN/VPN route and your private invitation. Sharing starts a new undo history; existing content is retained.");
                    ui.add_space(12.0);

                }
                if busy{ui.horizontal(|ui|{ui.spinner();ui.label("Connecting…");});}
            }
            if self.sharing.nearby.is_none() && !self.session.collaboration.as_ref().is_some_and(|s| s.host) {
                ui.add_enabled_ui(self.sharing.pending.is_none(), |ui| self.sharing.network_picker(ui));
            }
            self.nearby_controls(ui);
            if !self.sharing.error.is_empty(){ui.add_space(10.0);ui.label(&self.sharing.error);}
            });
            if self.session.collaboration.is_none() {
                let busy = self.sharing.pending.is_some();
                if self.sharing.joining {
                    let join=primary(ui,"Join",p,!busy&&!self.sharing.name.trim().is_empty()&&!self.sharing.invitation.trim().is_empty());
                    #[cfg(test)]ctx.data_mut(|d|d.insert_temp(Id::new("share_join_bounds"),join.rect));
                    if join.clicked(){
                        match live::Invite::parse(&self.sharing.invitation){Ok(invite)=>{self.sharing.pending=Some(live::join(invite,self.sharing.name.trim().into()));self.sharing.error.clear();},Err(e)=>self.sharing.error=e}
                    }
                } else {
                    let start=primary(ui,"Start sharing",p,!busy&&!self.home&&self.session.editor.collaboration_writable()&&!self.sharing.name.trim().is_empty());
                    #[cfg(test)]ctx.data_mut(|d|d.insert_temp(Id::new("share_start_bounds"),start.rect));
                    if start.clicked(){
                        match self.sharing.address(None, false){
                            Ok(ip)=>{self.sharing.pending=Some(live::host(self.session.editor.doc.clone(),ip,self.sharing.name.trim().into()));self.sharing.target=Some((self.session.editor.doc.id.clone(),self.session.editor.revision));self.sharing.error.clear();},
                            Err(e)=>self.sharing.error=e,
                        }
                    }
                }
            }
            ui.add_space(16.0);
            ui.with_layout(UiLayout::right_to_left(Align::Center),|ui|{if tonal(ui,"Done",p,true).clicked(){close=true;}});
        });
        if close || modal.should_close() {
            self.dialog = None;
            self.refocus = true;
        }
    }
}
impl AlphaDocs {
    fn nearby_controls(&mut self, ui: &mut Ui) {
        ui.add_space(12.0);
        ui.separator();
        ui.label(RichText::new("Invite a nearby device").strong());
        ui.label("Enable visibility on both computers on the same Wi-Fi or Ethernet network. The host starts sharing, chooses Can edit or Can view and clicks Invite. The other device chooses Join.");
        if !self.prefs.nearby_invites {
            ui.label("Incoming invitations are off. Enable them in Tools → Notification settings to receive an invite.");
        }
        if self.sharing.nearby.is_none() {
            let visible = tonal(
                ui,
                "Make this device visible",
                self.palette,
                self.sharing.pending.is_none() && !self.sharing.name.trim().is_empty(),
            );
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new("nearby_visible_bounds"), visible.rect));
            if visible.clicked() {
                self.sharing.error.clear();
                let host = self
                    .session
                    .collaboration
                    .as_ref()
                    .and_then(|s| s.edit_invite.as_ref())
                    .map(live::Invite::ip);
                match self
                    .sharing
                    .address(host, true)
                    .and_then(|ip| nearby::Nearby::start(ip, self.sharing.name.trim().into()))
                {
                    Ok(n) => self.sharing.nearby = Some(n),
                    Err(e) => self.sharing.error = e,
                }
            }
            ui.label(RichText::new("Opt-in: broadcasts your display name, device type and temporary device ID on the local network. Documents and private invitations are not broadcast.").size(12.0).color(self.palette.muted));
            return;
        }
        let (id, devices, status) = self
            .sharing
            .nearby
            .as_ref()
            .and_then(|n| {
                n.state.lock().ok().map(|s| {
                    (
                        s.id.chars().take(8).collect::<String>(),
                        s.devices.clone(),
                        s.status.clone(),
                    )
                })
            })
            .unwrap_or_default();
        if let Some(n) = &self.sharing.nearby {
            ui.label(RichText::new(format!("{} · {}  {id}", self.sharing.name, n.ip)).strong());
        }
        ui.label(status);
        let invitation = self
            .session
            .collaboration
            .as_ref()
            .filter(|s| s.host)
            .and_then(|s| {
                if self.sharing.viewer {
                    s.view_invite.clone()
                } else {
                    s.edit_invite.clone()
                }
            });
        if invitation.is_none() {
            ui.label("To join, wait for the host’s invitation. To invite someone, start sharing a document.");
        }
        let mut destination = None;
        for device in devices {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} · {} · {}",
                    device.name,
                    device.platform,
                    device.short_id()
                ));
                if tonal(ui, "Invite", self.palette, invitation.is_some()).clicked() {
                    destination = Some(device);
                }
            });
        }
        if let (Some(device), Some(invite), Some(nearby)) =
            (destination, invitation, &self.sharing.nearby)
            && let Err(e) = nearby.invite(
                device,
                self.sharing.name.clone(),
                self.session.editor.doc.title.clone(),
                self.sharing.viewer,
                &invite,
            )
        {
            self.sharing.error = e;
        }
        ui.label(RichText::new("Names are not verified accounts. Compare the short device ID on the other computer. Invitations are encrypted to the selected device. Visibility remains on until you stop it or close AlphaDocs. Some VPNs/firewalls block local discovery; Copy invitation still works.").size(12.0).color(self.palette.muted));
        if ui.button("Stop nearby visibility").clicked() {
            self.sharing.nearby = None;
            self.sharing.refresh(nearby::networks());
            self.sharing.error.clear();
        }
    }
    pub(super) fn nearby_prompt(&mut self, ctx: &Context) {
        if !self.prefs.nearby_invites {
            if let Some(n) = &self.sharing.nearby
                && let Ok(mut s) = n.state.lock()
            {
                s.offers.clear();
            }
            return;
        }
        let offer = self
            .sharing
            .nearby
            .as_ref()
            .and_then(|n| n.state.lock().ok().and_then(|s| s.offers.front().cloned()));
        let Some(offer) = offer else {
            return;
        };
        let mut decision = None;
        egui::Modal::new(Id::new("nearby_invitation")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.heading("Join a shared document?");
            ui.label(format!("{} invited you to “{}”.", offer.name, offer.title));
            ui.label(format!("Sender device ID: {}", offer.sender.chars().take(8).collect::<String>()));
            ui.label(if offer.viewer { "Invitation requests view-only access." } else { "Invitation requests live editing access." });
            ui.label("Names are chosen by the sender. Confirm this is the person/device you expect. Your open work is retained; joining opens a local copy and connects to the host.");
            ui.horizontal(|ui| {
                let decline = ui.button("Decline");
                let join = primary(ui, "Join", self.palette, self.sharing.pending.is_none());
                #[cfg(test)] ctx.data_mut(|d| { d.insert_temp(Id::new("nearby_decline_bounds"), decline.rect); d.insert_temp(Id::new("nearby_join_bounds"), join.rect); });
                if decline.clicked() { decision = Some(false); }
                if join.clicked() { decision = Some(true); }
            });
        });
        if let Some(join) = decision {
            let selected = self.sharing.nearby.as_ref().and_then(|n| {
                n.state.lock().ok().and_then(|mut s| {
                    let index = s.offers.iter().position(|o| o.same_request(&offer))?;
                    s.offers.remove(index)
                })
            });
            if join && let Some(offer) = selected {
                self.sharing.pending =
                    Some(live::join(offer.invite, self.sharing.name.trim().into()));
                self.sharing.error.clear();
                self.dialog = Some(Dialog::Share);
            }
        }
    }
    pub(super) fn collaboration_strip(&self, ui: &mut Ui) {
        let Some(session) = &self.session.collaboration else {
            return;
        };
        let Ok(room) = session.room.lock() else {
            return;
        };
        let mut peers = room
            .peers
            .values()
            .filter(|p| p.seen.elapsed() < Duration::from_secs(10))
            .collect::<Vec<_>>();
        peers.sort_by(|a, b| a.id.cmp(&b.id));
        Frame::new().inner_margin(Margin::symmetric(18, 4)).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("collaborator_roster").max_height(30.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Working together").strong());
                    ui.label(format!("{} (you)", room.local.name));
                    for peer in peers {
                        let tab = peer.presence.caret.as_ref().and_then(|a| self.session.editor.doc.tabs.iter().find(|t| t.id == a.tab));
                        let location = tab.map_or("Connected", |t| t.title.as_str());
                        let selected = peer.presence.caret.as_ref().zip(peer.presence.anchor.as_ref()).is_some_and(|(a,b)| a.tab != b.tab || a.cursor != b.cursor);
                        let color = participant_color(&peer.id);
                        ui.label(RichText::new(format!("● {} · {}{} · {}", peer.presence.name, location, if selected { " · Selecting text" } else { "" }, peer.id.chars().take(6).collect::<String>())).background_color(color).color(Color32::WHITE))
                            .on_hover_text("Matches this person's cursor and selection colour. Device IDs distinguish people using the same name; display names are not verified accounts.");
                    }
                    if room.peers.is_empty() { ui.label("Waiting for another person to join…"); }
                });
            });
        });
    }
}
fn participant_color(id: &str) -> Color32 {
    let colors = [
        Color32::from_rgb(0, 110, 86),
        Color32::from_rgb(121, 55, 163),
        Color32::from_rgb(24, 64, 137),
        Color32::from_rgb(170, 52, 73),
        Color32::from_rgb(150, 84, 0),
        Color32::from_rgb(0, 104, 125),
    ];
    colors[id
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize))
        % colors.len()]
}

pub(super) fn paint_presence(
    ui: &Ui,
    peers: &[(String, String, Position, Position)],
    line: &layout::Line,
    display: &egui::Galley,
    pos: Pos2,
    height: f32,
) {
    let mut badges = Vec::<Rect>::new();
    let mut ordered = peers.iter().collect::<Vec<_>>();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, name, caret, anchor) in ordered {
        let color = participant_color(id);
        let (s, e) = if caret < anchor {
            (*caret, *anchor)
        } else {
            (*anchor, *caret)
        };
        if line.address >= s.address && line.address <= e.address {
            let begin = if line.address == s.address {
                s.offset.max(line.start)
            } else {
                line.start
            };
            let end = if line.address == e.address {
                e.offset.min(line.end)
            } else {
                line.end
            };
            if end > begin {
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        pos + vec2(layout::display_x(display, line.start, begin), 0.0),
                        pos + vec2(layout::display_x(display, line.start, end), height),
                    ),
                    0,
                    color.gamma_multiply(0.18),
                );
            }
        }
        if caret.address == line.address && caret.offset >= line.start && caret.offset <= line.end {
            let x = pos.x + layout::display_x(display, line.start, caret.offset);
            ui.painter().line_segment(
                [pos2(x, pos.y), pos2(x, pos.y + height)],
                Stroke::new(2.0, color),
            );
            let galley = ui.painter().layout_no_wrap(
                format!(
                    "{} · {}",
                    name,
                    if caret == anchor {
                        "Caret"
                    } else {
                        "Selection"
                    }
                ),
                FontId::proportional(13.0),
                Color32::WHITE,
            );
            let size = galley.size() + vec2(12.0, 6.0);
            let clip = ui.clip_rect();
            let left = x.clamp(
                clip.left() + 2.0,
                (clip.right() - size.x - 2.0).max(clip.left() + 2.0),
            );
            let mut r =
                Rect::from_min_size(pos2(left, (pos.y - size.y).max(clip.top() + 2.0)), size);
            for _ in 0..8 {
                if badges.iter().all(|b| !b.intersects(r)) {
                    break;
                }
                r = r.translate(vec2(0.0, -size.y - 2.0));
            }
            badges.push(r);
            ui.painter().rect_filled(r, 3, color);
            ui.painter()
                .galley(r.min + vec2(6.0, 3.0), galley, Color32::WHITE);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app(theme: Theme) -> (Context, AlphaDocs) {
        let ctx = Context::default();
        fonts::install(&ctx);
        let mut app = AlphaDocs::fresh(
            &ctx,
            Preferences {
                theme,
                autosave: false,
                ..Default::default()
            },
            vec![],
        );
        app.home = false;
        (ctx, app)
    }
    fn frame(ctx: &Context, app: &mut AlphaDocs, events: Vec<Event>) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 900.0))),
                events,
                ..Default::default()
            },
            |ui| app.update_ui(ui),
        );
        output.textures_delta.clear();
    }
    fn click(ctx: &Context, app: &mut AlphaDocs, id: &str) {
        frame(ctx, app, vec![]);
        frame(ctx, app, vec![]);
        let r = ctx.data_mut(|d| d.get_temp::<Rect>(Id::new(id))).unwrap();
        assert!(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 900.0)).contains_rect(r));
        frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(r.center()),
                Event::PointerButton {
                    pos: r.center(),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                Event::PointerButton {
                    pos: r.center(),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    #[test]
    fn changing_wifi_refreshes_stale_addresses_without_broadcasting_on_another_network() {
        let wifi = |last| Network {
            ip: std::net::Ipv4Addr::new(192, 168, 1, last),
            label: "Wi-Fi".into(),
        };
        let mut share = ShareState::default();
        share.refresh(vec![wifi(2)]);
        assert_eq!(share.ip, "192.168.1.2");
        assert!(share.checked_address(vec![wifi(3)], None, true).is_err());
        assert_eq!(
            share.checked_address(vec![wifi(3)], None, true).unwrap(),
            IpAddr::V4(wifi(3).ip)
        );
        assert!(
            share
                .checked_address(vec![wifi(3)], Some(wifi(2).ip.into()), true)
                .is_err()
        );
        assert_eq!(
            share
                .checked_address(vec![wifi(3), wifi(4)], Some(wifi(4).ip.into()), true)
                .unwrap(),
            IpAddr::V4(wifi(4).ip)
        );
        share.refresh(vec![]);
        assert!(share.ip.is_empty());
        share.manual = true;
        share.ip = "192.168.1.99".into();
        assert!(share.checked_address(vec![wifi(3)], None, true).is_err());
        assert_eq!(share.ip, "192.168.1.99");
    }

    #[test]
    fn failed_visibility_returns_to_retry_and_rejects_loopback_in_share() {
        let (ctx, mut app) = app(Theme::Dark);
        app.sharing.name = "QA".into();
        app.sharing.manual = true;
        app.sharing.ip = "127.0.0.1".into();
        app.sharing.nearby = Some(nearby::Nearby::failed_for_test());
        app.execute(Action::Share, &ctx);
        frame(&ctx, &mut app, vec![]);
        assert!(app.sharing.nearby.is_none());
        assert_eq!(app.sharing.error, "Network disconnected");
        click(&ctx, &mut app, "nearby_visible_bounds");
        assert!(app.sharing.error.contains("Wi-Fi"), "{}", app.sharing.error);
        assert!(app.sharing.nearby.is_none());
    }

    #[test]
    fn nearby_receiver_requires_a_real_join_click_and_decline_keeps_local_work() {
        let hosted = live::host(
            Document::new("Incoming draft"),
            "127.0.0.1".parse().unwrap(),
            "Sender QA".into(),
        )
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
        let (ctx, mut receiver) = app(Theme::Light);
        receiver.sharing.name = "Receiver QA".into();
        receiver.session.editor.insert("Keep this local work");
        let original = receiver.session.editor.doc.clone();
        receiver.sharing.nearby = Some(crate::collaboration::nearby::Nearby::pending_for_test(
            hosted.edit_invite.clone().unwrap(),
        ));
        frame(&ctx, &mut receiver, vec![]);
        assert!(receiver.session.collaboration.is_none());
        assert_eq!(receiver.session.editor.doc, original);
        click(&ctx, &mut receiver, "nearby_decline_bounds");
        assert!(
            receiver
                .sharing
                .nearby
                .as_ref()
                .unwrap()
                .state
                .lock()
                .unwrap()
                .offers
                .is_empty()
        );
        assert!(receiver.sharing.pending.is_none());
        assert_eq!(receiver.session.editor.doc, original);
        receiver.sharing.nearby = Some(crate::collaboration::nearby::Nearby::pending_for_test(
            hosted.edit_invite.clone().unwrap(),
        ));
        click(&ctx, &mut receiver, "nearby_join_bounds");
        assert!(receiver.sharing.pending.is_some());
        for _ in 0..400 {
            frame(&ctx, &mut receiver, vec![]);
            if receiver.session.collaboration.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            receiver.session.collaboration.is_some(),
            "{}",
            receiver.sharing.error
        );
        assert_eq!(receiver.session.editor.doc.title, "Incoming draft");
        assert_ne!(receiver.session.editor.doc.id, original.id);
    }
    #[test]
    fn native_ui_frames_start_join_edit_and_view_without_overwriting_local_document() {
        for theme in [Theme::Light, Theme::Dark] {
            let (ctx, mut host) = app(theme);
            host.session.editor.insert("Shared content");
            host.sharing.manual = true;
            host.sharing.ip = "127.0.0.1".into();
            host.sharing.name = "Host QA".into();
            host.execute(Action::Share, &ctx);
            click(&ctx, &mut host, "share_start_bounds");
            for _ in 0..400 {
                frame(&ctx, &mut host, vec![]);
                if host.session.collaboration.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(
                host.session.collaboration.is_some(),
                "{}",
                host.sharing.error
            );
            let token = host
                .session
                .collaboration
                .as_ref()
                .unwrap()
                .view_invite
                .as_ref()
                .unwrap()
                .encode()
                .unwrap();
            let (gctx, mut guest) = app(theme);
            let previous_id = guest.session.editor.doc.id.clone();
            guest.sharing.joining = true;
            guest.sharing.name = "Viewer QA".into();
            guest.sharing.invitation = token;
            guest.execute(Action::Share, &gctx);
            click(&gctx, &mut guest, "share_join_bounds");
            assert!(
                guest.sharing.pending.is_some(),
                "Join must start the worker: {}",
                guest.sharing.error
            );
            for _ in 0..400 {
                frame(&gctx, &mut guest, vec![]);
                if guest.session.collaboration.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(
                guest.session.collaboration.is_some(),
                "{}",
                guest.sharing.error
            );
            assert!(guest.session.viewing);
            assert_ne!(guest.session.editor.doc.id, previous_id);
            assert_eq!(guest.session.editor.doc.text(), "Shared content");
            guest.dialog = None;
            gctx.memory_mut(|m| m.request_focus(Id::new("document_canvas")));
            frame(&gctx, &mut guest, vec![Event::Text("Denied".into())]);
            assert_eq!(guest.session.editor.doc.text(), "Shared content");
            host.dialog = None;
            ctx.memory_mut(|m| m.request_focus(Id::new("document_canvas")));
            frame(&ctx, &mut host, vec![Event::Text(" edit".into())]);
            for _ in 0..400 {
                frame(&ctx, &mut host, vec![]);
                frame(&gctx, &mut guest, vec![]);
                if guest.session.editor.doc.text() == host.session.editor.doc.text() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(
                guest.session.editor.doc.text(),
                host.session.editor.doc.text()
            );
            assert!(guest.session.editor.doc.text().contains(" edit"));
        }
    }
}
