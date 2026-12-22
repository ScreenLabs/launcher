mod motd;

pub(super) use motd::Font;

use std::cell::OnceCell;

use eframe::egui;
use launcher::{
    backend::{Command, Event},
    dirs::Dirs,
    instances::Instance,
    ping::PingResult,
    servers::Edit,
};
use uuid::Uuid;

use super::{App, quickplay::Held};
use crate::theme;

#[derive(Default)]
pub(super) struct List {
    request: Uuid,
    pub query: String,
    pub loading: bool,
    pub failed: bool,
    pub rows: Vec<Row>,
    /// The one being dragged to another place.
    pub held: Option<Held>,
    /// How tall the card of each row was, the last time it was drawn.
    pub heights: Vec<f32>,
    font: OnceCell<Font>,
}

pub(super) struct Row {
    pub name: String,
    pub address: String,
    pub icon: Option<egui::TextureHandle>,
    pub checking: bool,
    pub status: Option<PingResult>,
}

impl Row {
    pub fn new(name: String, address: String) -> Row {
        Row { name, address, icon: None, checking: true, status: None }
    }

    /// Takes the answer of a ping. `picture` names the server's picture.
    pub fn answer(&mut self, ctx: &egui::Context, picture: String, status: &Option<PingResult>) {
        self.checking = false;
        self.status = status.clone();
        if let Some(pixels) = self.status.as_mut().and_then(|status| status.icon.take()) {
            let image = egui::ColorImage::from_rgba_unmultiplied([launcher::icons::SIDE; 2], &pixels);
            self.icon = Some(ctx.load_texture(picture, image, egui::TextureOptions::NEAREST));
        }
    }

    /// `query` in lower case, against the name and the address.
    pub fn matches(&self, query: &str) -> bool {
        self.name.to_lowercase().contains(query) || self.address.to_lowercase().contains(query)
    }
}

impl List {
    /// The letters of the instance's own game, read once per list.
    pub fn font(&self, ctx: &egui::Context, dirs: &Dirs, instance: &Instance) -> &Font {
        self.font.get_or_init(|| Font::load(ctx, dirs, &instance.minecraft))
    }

    pub fn load(&mut self, instance: &Instance) -> Command {
        self.request = Uuid::new_v4();
        self.loading = true;
        self.failed = false;
        self.rows.clear();
        self.held = None;
        Command::LoadServers { instance: instance.id.clone(), request: self.request }
    }

    /// Asks for `edit`, on the list as it is on screen. A new order shows
    /// right away; the answer brings the one that was saved.
    pub fn edit(&mut self, instance: &Instance, edit: Edit) -> Command {
        let expected = self.rows.iter().map(|row| (row.name.clone(), row.address.clone())).collect();
        self.request = Uuid::new_v4();
        self.loading = true;
        if let Edit::Move { from, to } = edit {
            let row = self.rows.remove(from);
            self.rows.insert(to, row);
        }
        Command::EditServers { instance: instance.id.clone(), request: self.request, expected, edit }
    }

    pub fn apply(&mut self, ctx: &egui::Context, event: &Event) {
        match event {
            Event::Servers { request, entries } if *request == self.request => {
                self.loading = false;
                self.failed = entries.is_none();
                // What is known of a server stays until it answers again.
                let mut known = std::mem::take(&mut self.rows);
                let row = |(name, address): &(String, String)| {
                    match known.iter().position(|row| row.name == *name && row.address == *address) {
                        Some(index) => known.remove(index),
                        None => Row::new(name.clone(), address.clone()),
                    }
                };
                self.rows = entries.iter().flatten().map(row).collect();
            },
            Event::ServerPing { request, index, status } if *request == self.request => {
                let Some(row) = self.rows.get_mut(*index) else { return };
                row.answer(ctx, format!("server-{index}"), status);
            },
            _ => {},
        }
    }
}

/// True when the list can be changed: read, and with no game that would write over it.
pub(super) fn writable(app: &App, instance: &Instance) -> bool {
    let busy = app.model.preparing || app.model.games.iter().any(|game| game.instance == instance.id);
    !busy && !app.servers.loading && !app.servers.failed
}

pub(super) fn ping_color(ping: u64) -> egui::Color32 {
    if ping < 100 {
        theme::GOOD
    } else if ping < 200 {
        theme::PRIMARY
    } else {
        theme::BAD
    }
}
