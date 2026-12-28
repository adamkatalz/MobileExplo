use eframe::egui;
use std::{fs, io, path::{Path, PathBuf}};

const ROOT: &str = "/storage/emulated/0";

struct App {
    tabs: [PathBuf; 2],
    tab: usize,
    clip: Option<(PathBuf, bool)>, // path, is_move
    delete: Option<PathBuf>,
    hidden: bool,
    message: String,
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
    } else if kind.is_file() {
        fs::copy(from, to)?;
    }
    Ok(())
}

fn remove(p: &Path) -> io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

impl App {
    fn paste(&mut self) {
        let Some((from, is_move)) = self.clip.clone() else { return };
        let Some(name) = from.file_name() else { return };
        let to = self.tabs[self.tab].join(name);
        self.message = if to.exists() {
            "Something with that name is already here".into()
        } else if to.starts_with(&from) {
            "Can't put a folder inside itself".into()
        } else {
            let result = if is_move { fs::rename(&from, &to) } else { copy_all(&from, &to) };
            match result {
                Ok(()) => { self.clip = None; "Done".into() }
                Err(e) => format!("Error: {e}"),
            }
        };
    }

    fn new_folder(&mut self) {
        let dir = &self.tabs[self.tab];
        for n in 1..100 {
            let p = dir.join(format!("New folder {n}"));
            if !p.exists() {
                if let Err(e) = fs::create_dir(p) { self.message = format!("Error: {e}"); }
                return;
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(36.0); // clear the status bar
            ui.horizontal(|ui| {
                for i in 0..2 {
                    ui.selectable_value(&mut self.tab, i, format!("Tab {}", i + 1));
                }
                ui.checkbox(&mut self.hidden, "Hidden");
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("⬆ Up").clicked() && self.tabs[self.tab] != Path::new(ROOT) {
                    self.tabs[self.tab].pop();
                }
                if ui.button("New folder").clicked() { self.new_folder(); }
                if self.clip.is_some() && ui.button("Paste here").clicked() { self.paste(); }
            });
            ui.label(self.tabs[self.tab].display().to_string());
            if !self.message.is_empty() { ui.label(&self.message); }
            if let Some(p) = self.delete.clone() {
                ui.label(format!("Delete {} permanently?", p.display()));
                ui.horizontal(|ui| {
                    if ui.button("Yes, delete").clicked() {
                        self.message = match remove(&p) {
                            Ok(()) => "Deleted".into(),
                            Err(e) => format!("Error: {e}"),
                        };
                        self.delete = None;
                    }
                    if ui.button("Cancel").clicked() { self.delete = None; }
                });
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let entries = match fs::read_dir(&self.tabs[self.tab]) {
                Ok(r) => r,
                Err(e) => {
                    ui.label(format!("{e}\nTurn on 'All files access' for this app in Settings."));
                    return;
                }
            };
            let mut list: Vec<(bool, String, PathBuf)> = entries
                .flatten()
                .map(|e| (!e.path().is_dir(), e.file_name().to_string_lossy().into_owned(), e.path()))
                .filter(|e| self.hidden || !e.1.starts_with('.'))
                .collect();
            list.sort_by_key(|e| (e.0, e.1.to_lowercase()));
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (is_file, name, path) in list {
                    ui.horizontal(|ui| {
                        ui.menu_button("⋮", |ui| {
                            for (label, is_move) in [("Copy", false), ("Move", true)] {
                                if ui.button(label).clicked() {
                                    self.clip = Some((path.clone(), is_move));
                                    ui.close_menu();
                                }
                            }
                            if ui.button("Delete").clicked() {
                                self.delete = Some(path.clone());
                                ui.close_menu();
                            }
                        });
                        let icon = if is_file { "🗋" } else { "🗀" };
                        if ui.button(format!("{icon} {name}")).clicked() && !is_file {
                            self.tabs[self.tab] = path.clone();
                        }
                    });
                }
            });
        });
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |b| { b.with_android_app(app); })),
        ..Default::default()
    };
    let state = App {
        tabs: [ROOT.into(), ROOT.into()],
        tab: 0,
        clip: None,
        delete: None,
        hidden: false,
        message: String::new(),
    };
    let _ = eframe::run_native("Rust Files", options, Box::new(|cc| {
        cc.egui_ctx.set_zoom_factor(1.3);
        Ok(Box::new(state))
    }));
}
