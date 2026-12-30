use super::*;
pub struct Closed {
    path: Option<PathBuf>,
    text: Option<String>,
    cursor: i32,
    mode: usize,
    format: document::Format,
}
impl App {
    pub fn keep_closed(&self, index: usize) {
        let tabs = self.tabs.borrow();
        let t = &tabs[index];
        let text = if t.document.path.is_none() {
            Self::editor_text(t.editor)
                .ok()
                .filter(|x| !x.is_empty() && x.len() < 4_000_000)
        } else {
            None
        };
        if text.is_none() && t.document.path.is_none() {
            return;
        }
        let mut stack = self.closed.borrow_mut();
        if stack.len() >= 12 {
            stack.remove(0);
        }
        stack.push(Closed {
            path: t.document.path.clone(),
            text,
            cursor: editor::selection(t.editor).end,
            mode: t.document.mode,
            format: t.document.format,
        });
    }
    pub fn reopen(&self) {
        let last = self.closed.borrow_mut().pop();
        let Some(last) = last else {
            return;
        };
        if let Some(path) = last.path {
            self.open_files(vec![path.clone()]);
            if self.tabs.borrow()[self.active.get()].document.path.as_ref() != Some(&path) {
                return;
            }
            let before = self.language();
            self.tabs.borrow_mut()[self.active.get()].document.mode = last.mode;
            if self.language() != before {
                self.configure(self.active_editor());
            }
            self.layout();
        } else if self.add_tab(
            &last.text.unwrap_or_default(),
            Document {
                format: last.format,
                mode: last.mode,
                ..Default::default()
            },
        ) {
            self.editor_changed(self.active_editor());
        } else {
            return;
        }
        self.restore_cursor(last.cursor);
    }
    pub fn tab_action(&self, i: usize, id: u16) {
        let (hwnd, path, format) = {
            let tabs = self.tabs.borrow();
            let t = &tabs[i];
            (t.editor, t.document.path.clone(), t.document.format)
        };
        match id {
            PIN => {
                let target = {
                    let mut tabs = self.tabs.borrow_mut();
                    let count = tabs.iter().filter(|t| t.document.pinned).count();
                    let pin = !tabs[i].document.pinned;
                    tabs[i].document.pinned = pin;
                    if pin {
                        count
                    } else {
                        count.saturating_sub(1)
                    }
                };
                self.select(i);
                self.move_tab(i, target);
            }
            DUPLICATE => {
                if let Ok(text) = Self::editor_text(hwnd) {
                    let mode = self.language_of(hwnd) + 1;
                    if self.add_tab(
                        &text,
                        Document {
                            mode,
                            format,
                            ..Default::default()
                        },
                    ) {
                        self.editor_changed(self.active_editor());
                    }
                }
            }
            PATH_COPY => {
                if let Some(path) = path {
                    unsafe {
                        let bytes: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
                        if OpenClipboard(self.window.get()) != 0 {
                            let mem = GlobalAlloc(0x42, bytes.len() * 2);
                            let ptr = GlobalLock(mem);
                            if !ptr.is_null() {
                                ptr.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                                GlobalUnlock(mem);
                            }
                            if ptr.is_null()
                                || EmptyClipboard() == 0
                                || SetClipboardData(13, mem) == 0
                            {
                                GlobalFree(mem);
                            }
                            CloseClipboard();
                        }
                    }
                }
            }
            LOCATION => {
                if let Some(folder) = path.as_ref().and_then(|p| p.parent()) {
                    if std::process::Command::new(
                        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
                            .join("explorer.exe"),
                    )
                    .arg(folder)
                    .spawn()
                    .is_err()
                    {
                        self.error("No se pudo abrir la carpeta.");
                    }
                }
            }
            REOPEN => self.reopen(),
            _ => {}
        }
    }
    pub fn refresh_names(&self) {
        let n = self.tabs.borrow().len();
        for i in 0..n {
            self.update_name(i);
        }
    }
    pub fn update_name(&self, i: usize) {
        let hwnd = {
            let tabs = self.tabs.borrow();
            let Some(t) = tabs.get(i) else {
                return;
            };
            if t.document.path.is_some() {
                return;
            }
            t.editor
        };
        let mut buf = [0u16; 160];
        let n = if self.options.get().names {
            unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), 160) }
        } else {
            0
        };
        let name = String::from_utf16_lossy(&buf[..n as usize])
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .chars()
            .take(48)
            .collect::<String>();
        if self.tabs.borrow()[i].document.title != name {
            self.tabs.borrow_mut()[i].document.title = name;
            self.update_label(i);
            unsafe {
                InvalidateRect(self.tab_strip.get(), null(), 0);
            }
        }
    }
    pub fn allow_save(&self, index: usize, path: &Path) -> bool {
        let disk = fs::read(path);
        let conflict = {
            let tabs = self.tabs.borrow();
            let t = &tabs[index];
            t.document.path.as_deref() == Some(path)
                && match (&disk, &t.document.saved_bytes) {
                    (Ok(a), Some(b)) => a != b,
                    _ => true,
                }
        };
        if conflict {
            let question=format!("«{}» cambió fuera de Blog-Rust o se recuperó de un borrador. ¿Quieres sobrescribirlo? Elige No para volver al editor y usar Guardar como.",path.display());
            if self.message(&question, MB_YESNOCANCEL | MB_ICONWARNING) != IDYES {
                return false;
            }
        }
        if let (Ok(bytes), Some(rec)) = (disk, recovery::new_record()) {
            let tmp = rec.with_extension("snapshot");
            if recovery::save(&tmp, Some(path), &bytes).is_ok() {
                self.archive_draft(&tmp);
                let _ = fs::remove_file(tmp);
            }
        }
        true
    }
}
