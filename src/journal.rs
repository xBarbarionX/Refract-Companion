use crate::bench::now;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::PathBuf};

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    id: u64,
    created: String,
    modified: String,
    edits: u32,
    title: String,
    body: String,
    level: String,
    source: String,
    status: String,
}
impl Entry {
    fn matches(&self, q: &str, level: &str, source: &str, date: &str) -> bool {
        (level == "All" || level == self.level)
            && (source == "All" || source == self.source)
            && self.modified.starts_with(date.trim())
            && (q.is_empty()
                || self.title.to_lowercase().contains(q)
                || self.body.to_lowercase().contains(q))
    }
}
#[derive(Serialize, Deserialize)]
struct Book {
    enabled: bool,
    limit: usize,
    next: u64,
    rows: Vec<Entry>,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            enabled: true,
            limit: 100,
            next: 0,
            rows: vec![],
        }
    }
}
#[derive(Default)]
pub struct History {
    book: Book,
    file: PathBuf,
    last: Option<u64>,
    active: Option<u64>,
    pub open: bool,
    query: String,
    date: String,
    level: usize,
    source: usize,
    oldest: bool,
    confirm: bool,
    export: bool,
    blocked: bool,
    notice: String,
    page: usize,
}
fn atomic(file: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    let tmp = file.with_extension("writing");
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, file)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
impl History {
    pub fn load() -> Self {
        if !cfg!(test)
            && std::env::var_os("LOCALAPPDATA").is_none_or(|v| !PathBuf::from(v).is_absolute())
        {
            let mut h = Self::default();
            h.blocked = true;
            h.book.enabled = false;
            h.notice = "Local data unavailable. History is disabled.".into();
            return h;
        }
        Self::from(crate::path().with_file_name("notifications.json"))
    }
    fn from(file: PathBuf) -> Self {
        let mut h = Self {
            file,
            ..Default::default()
        };
        // The app holds the single-instance lock. A stale staging file may contain private text.
        let stage = h.file.with_extension("writing");
        if let Err(err) = fs::remove_file(stage) {
            if err.kind() != std::io::ErrorKind::NotFound {
                h.blocked = true;
                h.book.enabled = false;
                h.notice = "History staging file unavailable. Check local data permissions.".into();
                return h;
            }
        }
        let read = || -> std::io::Result<Book> {
            let meta = fs::metadata(&h.file)?;
            if meta.len() > 5 * 1024 * 1024 {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let book: Book = serde_json::from_slice(&fs::read(&h.file)?)?;
            if !(1..=200).contains(&book.limit) || book.rows.len() > book.limit {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            Ok(book)
        };
        match read() {
            Ok(b) => h.book = b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                h.blocked = true;
                h.book.enabled = false;
                h.notice =
                    "History unreadable. Recording paused. Clear all to reset the file.".into()
            }
        }
        h
    }
    fn save(&mut self) {
        if self.blocked {
            return;
        }
        self.book.rows.truncate(self.book.limit);
        let mut bytes = serde_json::to_vec(&self.book).unwrap();
        if bytes.len() > 5 * 1024 * 1024 {
            let mut excess = bytes.len() - 5 * 1024 * 1024;
            while excess > 0 {
                let Some(row) = self.book.rows.pop() else {
                    break;
                };
                excess = excess.saturating_sub(serde_json::to_vec(&row).unwrap().len() + 1);
            }
            bytes = serde_json::to_vec(&self.book).unwrap();
        }
        let result = atomic(&self.file, &bytes);
        self.notice = if result.is_err() {
            "History could not be saved. Changes are session only. Check local data and retry."
                .into()
        } else {
            String::new()
        };
    }
    pub fn begin(&mut self, p: &serde_json::Value, manual: bool, live: bool) {
        self.active = None;
        let update = p.get("id").is_some();
        let previous = if manual { self.last.take() } else { None };
        if self.blocked || !self.book.enabled {
            return;
        }
        let field = |key: &str| p[key].as_str().unwrap_or_default().to_owned();
        let title = field("title");
        let source = if manual {
            "Manual"
        } else if title.contains("battery") {
            "VR battery"
        } else if title.contains("and") {
            "CPU + GPU"
        } else if title.starts_with("CPU") {
            "CPU"
        } else {
            "GPU"
        };
        let rows = &mut self.book.rows;
        let time = now();
        self.book.next = self.book.next.saturating_add(1);
        let mut e = Entry {
            id: self.book.next,
            created: time.clone(),
            modified: time,
            edits: 0,
            title,
            body: field("body"),
            source: source.into(),
            level: field("level"),
            status: if live {
                "Submitted / unconfirmed"
            } else {
                "Local"
            }
            .into(),
        };
        if update {
            e.edits = 1;
            if let Some(i) = rows.iter().position(|x| Some(x.id) == previous) {
                let old = rows.remove(i);
                e.id = old.id;
                e.created = old.created;
                e.edits = old.edits.saturating_add(1);
            }
        }
        if manual {
            self.last = Some(e.id)
        }
        if live {
            self.active = Some(e.id)
        }
        rows.insert(0, e);
        self.save();
    }
    pub fn finish(&mut self, status: &str) {
        if let Some(id) = self.active.take() {
            if let Some(e) = self.book.rows.iter_mut().find(|e| e.id == id) {
                e.status = status.into();
                self.save()
            }
        }
    }
    fn clear(&mut self) {
        if self.file.as_os_str().is_empty() {
            return;
        }
        let mut ok = true;
        for f in [self.file.clone(), self.file.with_extension("writing")] {
            if let Err(e) = fs::remove_file(f) {
                ok &= e.kind() == std::io::ErrorKind::NotFound
            }
        }
        self.query.clear();
        self.date.clear();
        self.export = false;
        self.book.rows.clear();
        self.active = None;
        self.last = None;
        self.blocked = !ok;
        if ok {
            self.save()
        } else {
            self.notice =
                "Could not clear history on disk. Check folder permissions and retry.".into()
        }
    }
    fn filtered(&self) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
        let mut found: Vec<_> = self
            .book
            .rows
            .iter()
            .enumerate()
            .filter(|(_, e)| e.matches(&q, LEVEL[self.level], SOURCE[self.source], &self.date))
            .map(|(i, _)| i)
            .collect();
        if self.oldest {
            found.reverse()
        }
        found
    }
    fn write_export(&self, indices: &[usize]) -> std::io::Result<PathBuf> {
        let rows: Vec<_> = indices.iter().map(|&i| &self.book.rows[i]).collect();
        let file = self
            .file
            .with_file_name(format!("History-{}.json", now().replace(':', "-")));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?;
        f.write_all(&serde_json::to_vec_pretty(&rows)?)?;
        Ok(file)
    }
}
const LEVEL: [&str; 5] = ["All", "info", "success", "warning", "error"];
const SOURCE: [&str; 6] = ["All", "Manual", "CPU", "GPU", "CPU + GPU", "VR battery"];
use eframe::egui::{self, Color32, RichText, Ui};
impl History {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.label("Companion messages only. Acknowledgement means Refract replied. Headset display cannot be confirmed.");
        let mut save = false;
        ui.horizontal_wrapped(|ui| {
            save |= ui
                .add_enabled(
                    !self.blocked,
                    egui::Checkbox::new(&mut self.book.enabled, "Record locally"),
                )
                .changed();
            ui.label("Keep latest");
            for n in [25, 50, 100, 200] {
                save |= ui
                    .selectable_value(&mut self.book.limit, n, n.to_string())
                    .changed();
            }
            ui.separator();
            if ui
                .add_enabled(
                    !self.blocked && !self.book.rows.is_empty(),
                    egui::Button::new("Export matches"),
                )
                .clicked()
            {
                self.export = true;
            }
            if ui.button("Clear all").clicked() {
                self.confirm = true;
            }
        });
        if save {
            self.save()
        }
        ui.small("Plain text in About → Local data. Reducing retention removes older entries. Exports stay separate.");
        if !self.notice.is_empty() {
            ui.label(&self.notice);
            if !self.blocked
                && self.notice.contains("session only")
                && ui.button("Retry save").clicked()
            {
                self.save()
            }
        }
        if self.confirm {
            ui.horizontal_wrapped(|ui| {
                ui.label("Delete all recorded messages, including any unreadable history?");
                if ui.button("Delete permanently").clicked() {
                    self.clear();
                    self.confirm = false;
                }
                if ui.button("Cancel").clicked() {
                    self.confirm = false;
                }
            });
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(195.)
                    .hint_text("Search titles and messages"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.date)
                    .desired_width(110.)
                    .hint_text("YYYY-MM-DD"),
            );
            for (name, values, index) in [
                ("Severity", &LEVEL[..], &mut self.level),
                ("Source", &SOURCE[..], &mut self.source),
            ] {
                egui::ComboBox::from_id_salt(name)
                    .selected_text(format!("{name} · {}", values[*index]))
                    .show_ui(ui, |ui| {
                        for (i, value) in values.iter().enumerate() {
                            ui.selectable_value(index, i, *value);
                        }
                    });
            }
            if ui
                .button(if self.oldest {
                    "Oldest first"
                } else {
                    "Newest first"
                })
                .clicked()
            {
                self.oldest = !self.oldest;
                self.page = 0
            }
            if ui.button("Reset filters").clicked() {
                self.query.clear();
                self.date.clear();
                self.level = 0;
                self.source = 0;
                self.page = 0
            }
        });
        let found = self.filtered();
        if self.export {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Save {} messages as readable JSON in Local data?",
                    found.len()
                ));
                if ui.button("Save export").clicked() {
                    self.notice = match self.write_export(&found) {
                        Ok(f) => format!(
                            "Saved {} in Local data",
                            f.file_name().unwrap().to_string_lossy()
                        ),
                        Err(_) => "Export failed. Check write access or retry in a second.".into(),
                    };
                    self.export = false;
                }
                if ui.button("Cancel export").clicked() {
                    self.export = false;
                }
            });
        }
        self.page = self.page.min(found.len().saturating_sub(1) / 10);
        ui.horizontal(|ui| {
            ui.strong(format!("{} messages", found.len()));
            if found.len() > 10 {
                if self.page > 0 && ui.button("Previous").clicked() {
                    self.page -= 1
                }
                ui.label(format!("Page {}", self.page + 1));
                if (self.page + 1) * 10 < found.len() && ui.button("Next").clicked() {
                    self.page += 1
                }
            }
        });
        if found.is_empty() {
            ui.label(
                "No matching messages. Use Simulate in the composer to try a local notification.",
            );
        }
        let mut remove = None;
        for &i in found.iter().skip(self.page * 10).take(10) {
            let e = &self.book.rows[i];
            let (icon, colour) = match e.level.as_str() {
                "error" => ("×", ui.visuals().error_fg_color),
                "warning" => ("!", ui.visuals().warn_fg_color),
                "success" => (
                    "+",
                    if ui.visuals().dark_mode {
                        Color32::from_rgb(68, 211, 164)
                    } else {
                        Color32::from_rgb(0, 108, 77)
                    },
                ),
                _ => ("i", ui.visuals().hyperlink_color),
            };
            ui.push_id(e.id, |ui| {
                egui::Frame::group(ui.style())
                    .corner_radius(9.)
                    .inner_margin(12.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("{}   {}", icon, e.level.to_uppercase()))
                                    .strong()
                                    .color(colour),
                            );
                            ui.strong(&e.title);
                            ui.separator();
                            ui.label(&e.source);
                            ui.weak(&e.modified);
                        });
                        ui.add(egui::Label::new(&e.body).wrap());
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(&e.status);
                            if e.edits > 0 {
                                ui.label(format!(
                                    "Updated ×{}   ·   Created {}",
                                    e.edits, e.created
                                ));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Delete").clicked() {
                                        remove = Some(i);
                                    }
                                    if ui.button("Copy").clicked() {
                                        ui.ctx().copy_text(format!("{}\n{}", e.title, e.body));
                                    }
                                },
                            );
                        });
                    });
            });
            ui.add_space(4.);
        }
        if let Some(i) = remove {
            self.book.rows.remove(i);
            self.save()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn history() -> History {
        let f = crate::path().with_file_name("notifications.json");
        let _ = fs::remove_file(&f);
        History::from(f)
    }
    fn sample() -> serde_json::Value {
        json!({"title":"Sample reminder","body":"Water","level":"info"})
    }
    #[test]
    fn local_and_updates() {
        let mut h = history();
        let mut m = sample();
        h.begin(&m, true, false);
        h.begin(&m, true, false);
        let id = h.book.rows[0].id;
        h.begin(
            &json!({"title":"GPU temperature","body":"hot","level":"warning"}),
            false,
            true,
        );
        h.finish("Delivery unknown");
        m["id"] = json!("simulated-notification");
        m["body"] = json!("Edited");
        h.begin(&m, true, false);
        assert_eq!(h.book.rows.len(), 3);
        assert_eq!(h.book.rows[0].id, id);
        assert_eq!(h.book.rows[0].edits, 1);
        assert_eq!(h.book.rows[1].source, "GPU");
        let h = History::from(h.file);
        assert_eq!(h.book.rows[0].body, "Edited");
        assert_eq!(h.book.rows[1].status, "Delivery unknown");
    }
    #[test]
    fn search_sort_export() {
        let mut h = history();
        h.begin(&sample(), true, false);
        for name in [
            "CPU temperature",
            "CPU and GPU temperature",
            "Critical VR battery",
        ] {
            h.begin(
                &json!({"title":name,"level":"error","body":"Tracker 3%"}),
                false,
                true,
            );
            h.finish("Acknowledged by Refract");
        }
        h.oldest = true;
        assert_eq!(h.filtered(), [3, 2, 1, 0]);
        h.query = "TRACK".into();
        h.level = 4;
        h.source = 5;
        assert_eq!(h.filtered(), [0]);
        let f = h.write_export(&h.filtered()).unwrap();
        let rows: Vec<Entry> = serde_json::from_slice(&fs::read(&f).unwrap()).unwrap();
        assert_eq!(rows.len(), 1);
        fs::remove_file(f).unwrap();
        h.date = "1900".into();
        assert!(h.filtered().is_empty());
    }
    #[test]
    fn retention_disable_clear() {
        let mut h = history();
        h.book.limit = 25;
        for _ in 0..30 {
            h.begin(&sample(), true, false);
        }
        assert_eq!(h.book.rows.len(), 25);
        h.book.rows.remove(0);
        h.save();
        assert_eq!(History::from(h.file.clone()).book.rows.len(), 24);
        h.book.enabled = false;
        h.clear();
        let mut h = History::from(h.file);
        h.begin(&sample(), true, true);
        assert!(h.book.rows.is_empty());
        assert!(!h.book.enabled);
        assert!(!fs::read_to_string(h.file).unwrap().contains("Water"));
    }
    #[test]
    fn damaged_history_pauses() {
        let mut h = history();
        h.save();
        fs::write(&h.file, b"broken").unwrap();
        let mut h = History::from(h.file);
        assert!(h.blocked);
        h.begin(&sample(), true, false);
        assert_eq!(fs::read(&h.file).unwrap(), b"broken");
        h.clear();
        assert!(!History::from(h.file).blocked);
    }
    #[test]
    fn severities_and_failures() {
        let mut h = history();
        for level in ["info", "success", "warning", "error"] {
            let m = crate::notifications::payload("Title", "Test", level, 8., None).unwrap();
            h.begin(&m, true, true);
            h.finish("Failed");
            assert_eq!(h.book.rows[0].status, "Failed");
            assert_eq!(h.book.rows[0].level, level);
        }
    }

    #[test]
    fn interrupted_write_preserves_committed_messages() {
        let mut h = history();
        h.begin(&sample(), true, false);
        let tmp = h.file.with_extension("writing");
        fs::write(&tmp, b"partial").unwrap();
        let restored = History::from(h.file);
        assert_eq!(restored.book.rows.len(), 1);
        assert!(!tmp.exists());
    }
    #[test]
    fn pending_update_does_not_restore_deleted_text() {
        let mut h = history();
        h.begin(&sample(), true, true);
        h.clear();
        h.finish("Acknowledged by Refract");
        assert!(History::from(h.file).book.rows.is_empty());
    }
    #[test]
    fn integration_manual_then_sensor() {
        let mut a = crate::App::new(&egui::Context::default());
        a.journal = history();
        a.live = false;
        a.dispatch(sample(), true);
        for _ in 0..100 {
            a.service();
            if a.pending.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let id = a.last_id.clone().unwrap();
        let mut update = sample();
        update["id"] = json!(id);
        update["body"] = json!("Revision");
        a.dispatch(update, true);
        for _ in 0..100 {
            a.service();
            if a.pending.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(a.journal.book.rows.len(), 1);
        assert_eq!(a.journal.book.rows[0].edits, 1);
        assert_eq!(a.last_id.as_deref(), Some(id.as_str()));
        a.sample.cpu_temp = Some(98.0);
        a.sample.gpu_temp = Some(99.0);
        let p = a.temperature_warning(std::time::Instant::now()).unwrap();
        a.journal.begin(&p, false, false);
        assert_eq!(a.journal.book.rows[0].source, "CPU + GPU");
        assert_eq!(a.journal.book.rows[1].body, "Revision");
    }
}
