use super::*;
use std::collections::BTreeMap;
use std::io::{self, Read};

const LEGACY: &[u8] = b"BlogRustTabs1\n";
const MAGIC: &[u8] = b"BlogRustTabs3\n";

#[derive(Default)]
pub struct Session {
    ready: Cell<bool>,
    saved: RefCell<Vec<u8>>,
    deferred: Cell<bool>,
    failed: Cell<bool>,
    state_failed: Cell<bool>,
}

struct Entry {
    original: Option<PathBuf>,
    record: Option<PathBuf>,
    cursor: i32,
    flags: [u8; 2],
}

pub(super) fn put_path(output: &mut Vec<u8>, path: Option<&Path>) {
    if let Some(path) = path {
        output.extend(path.as_os_str().encode_wide().flat_map(u16::to_le_bytes));
    }
    output.extend([0, 0]);
}

pub(super) fn get_path(input: &mut &[u8]) -> Option<Option<PathBuf>> {
    let mut units = Vec::new();
    loop {
        let mut bytes = [0; 2];
        input.read_exact(&mut bytes).ok()?;
        let unit = u16::from_le_bytes(bytes);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    Some((!units.is_empty()).then(|| PathBuf::from(OsString::from_wide(&units))))
}

fn manifest() -> Option<PathBuf> {
    appearance::data_dir().map(|dir| dir.join("pestanas.bin"))
}

fn read_manifest(bytes: &[u8]) -> Option<(bool, usize, Vec<Entry>)> {
    let (mut data, clean, legacy) = if let Some(data) = bytes
        .strip_prefix(MAGIC)
        .or_else(|| bytes.strip_prefix(b"BlogRustTabs2\n"))
    {
        let (&flag, rest) = data.split_first()?;
        (rest, flag == 1, false)
    } else {
        (bytes.strip_prefix(LEGACY)?, false, true)
    };
    let mut index = [0; 4];
    data.read_exact(&mut index).ok()?;
    let mut entries = Vec::new();
    while !data.is_empty() {
        let original = get_path(&mut data)?;
        let record = get_path(&mut data)?;
        if original.as_ref().is_some_and(|path| !path.is_absolute()) {
            return None;
        }
        let mut cursor = [0; 4];
        if !legacy {
            data.read_exact(&mut cursor).ok()?;
        }
        let mut flags = [0; 2];
        if bytes.starts_with(MAGIC) {
            data.read_exact(&mut flags).ok()?;
        }
        entries.push(Entry {
            flags,
            original,
            record,
            cursor: i32::from_le_bytes(cursor).max(0),
        });
    }
    Some((clean, u32::from_le_bytes(index) as usize, entries))
}

impl App {
    fn manifest_bytes(&self, clean: bool) -> Vec<u8> {
        let tabs = self.tabs.borrow();
        if tabs.len() == 1
            && tabs[0].document.path.is_none()
            && tabs[0].draft.is_none()
            && tabs[0].document.mode == 0
            && !tabs[0].document.pinned
        {
            return Vec::new();
        }
        let mut bytes = MAGIC.to_vec();
        bytes.push(u8::from(clean));
        bytes.extend((self.active.get() as u32).to_le_bytes());
        for tab in tabs.iter() {
            put_path(&mut bytes, tab.document.path.as_deref());
            put_path(
                &mut bytes,
                tab.draft
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(Path::new),
            );
            bytes.extend(editor::selection(tab.editor).end.max(0).to_le_bytes());
            bytes.extend([tab.document.mode as u8, tab.document.pinned as u8]);
        }
        bytes
    }

    fn save_manifest(&self, clean: bool) -> io::Result<()> {
        if self.session.deferred.get() {
            return Ok(());
        }
        let bytes = self.manifest_bytes(clean);
        if *self.session.saved.borrow() == bytes {
            return Ok(());
        }
        let path = manifest().ok_or(io::ErrorKind::NotFound)?;
        if bytes.is_empty() {
            if let Err(error) = fs::remove_file(path) {
                if error.kind() != io::ErrorKind::NotFound {
                    return Err(error);
                }
            }
        } else {
            fs::create_dir_all(path.parent().ok_or(io::ErrorKind::NotFound)?)?;
            document::write(&path, &bytes)?;
        }
        self.session.saved.replace(bytes);
        Ok(())
    }

    pub fn checkpoint(&self) {
        if !self.session.ready.get() || self.window.get() == 0 {
            return;
        }
        // Reserve the names before committing content. Even an interruption
        // immediately after a draft write leaves its tab and position known.
        for tab in self.tabs.borrow_mut().iter_mut() {
            if tab.recovery_pending && tab.draft.is_none() {
                tab.draft = recovery::new_record();
            }
        }
        let manifest_failed = self.save_manifest(false).is_err();
        self.session.state_failed.set(self.save_state().is_err());
        self.write_drafts();
        let failed = manifest_failed || self.tabs.borrow().iter().any(|tab| tab.recovery_pending);
        if self.session.failed.replace(failed) != failed {
            self.layout();
        }
    }

    pub fn recovery_failed(&self) -> bool {
        self.session.failed.get()
    }

    pub fn finish_session(&self) -> bool {
        if !self.options.get().tabs && !self.session.deferred.get() {
            let n = self.tabs.borrow().len();
            for i in 0..n {
                if !self.can_discard(i) {
                    return false;
                }
            }
            let _ = self.save_state();
            for t in self.tabs.borrow().iter() {
                recovery::remove(t.draft.as_deref());
            }
            recovery::remove(manifest().as_deref());
            self.session.ready.set(false);
            return true;
        }
        self.checkpoint();
        if self.recovery_failed() {
            let count = self.tabs.borrow().len();
            if (0..count).any(|index| !self.can_discard(index)) {
                return false;
            }
            let warning = "No se pudo guardar la sesión. ¿Cerrar de todas formas? Podrían faltar pestañas al volver.";
            if self.message(warning, MB_YESNOCANCEL | MB_ICONWARNING) != IDYES
                || self.activation.get()
            {
                return false;
            }
            for tab in self.tabs.borrow().iter() {
                recovery::remove(tab.draft.as_deref());
            }
            self.session.ready.set(false);
            return true;
        }
        if self.session.state_failed.get() {
            let warning = "No se pudieron guardar la posición de la ventana y los archivos recientes. ¿Cerrar de todas formas?";
            if self.message(warning, MB_YESNOCANCEL | MB_ICONWARNING) != IDYES
                || self.activation.get()
            {
                return false;
            }
        }
        if self.session.deferred.get() {
            // Preserve the previously deferred session as well as today's tabs.
            let previous = read_manifest(&self.session.saved.borrow())
                .unwrap_or_default()
                .2;
            let mut combined = self.manifest_bytes(false);
            if !combined.is_empty() {
                for entry in previous {
                    put_path(&mut combined, entry.original.as_deref());
                    put_path(&mut combined, entry.record.as_deref());
                    combined.extend(entry.cursor.to_le_bytes());
                    combined.extend(entry.flags);
                }
                if !manifest().is_some_and(|file| document::write(&file, &combined).is_ok()) {
                    self.error("No se pudo conservar la sesión anterior.");
                    return false;
                }
            }
        } else if self.save_manifest(true).is_err() {
            self.error("No se pudo guardar la sesión. Intenta cerrar de nuevo.");
            return false;
        }
        self.session.ready.set(false);
        true
    }

    pub fn start_session(&self) {
        let mut drafts = BTreeMap::new();
        for draft in recovery::load() {
            if let Some(name) = draft.record.file_name() {
                drafts.insert(PathBuf::from(name), draft);
            }
        }
        let bytes = manifest()
            .and_then(|path| fs::read(path).ok())
            .unwrap_or_default();
        let (clean, active, entries) = read_manifest(&bytes).unwrap_or_default();
        self.session.saved.replace(bytes);
        if !entries.is_empty() || !drafts.is_empty() {
            let answer = if clean {
                IDYES
            } else {
                let prompt = "Blog-Rust se cerró de forma inesperada. ¿Quieres recuperar las pestañas y los borradores?\n\nSí recupera la sesión. No descarta la sesión anterior. Cancelar la deja para otro inicio.";
                self.message(prompt, MB_YESNOCANCEL | MB_ICONWARNING)
            };
            if answer == IDYES {
                let mut restored = 0;
                let mut selected = 0;
                for (index, entry) in entries.into_iter().enumerate() {
                    let draft = entry
                        .record
                        .and_then(|name| drafts.remove(&name))
                        .or_else(|| {
                            let path = entry.original.as_ref()?;
                            let key = drafts
                                .iter()
                                .find(|(_, draft)| draft.original.as_ref() == Some(path))?
                                .0
                                .clone();
                            drafts.remove(&key)
                        });
                    if self.restore_entry(entry.original, draft, restored == 0, entry.flags) {
                        self.update_name(self.active.get());
                        if self.options.get().cursor {
                            self.restore_cursor(entry.cursor);
                        }
                        if index == active {
                            selected = self.active.get();
                        }
                        restored += 1;
                    }
                }
                for draft in drafts.into_values() {
                    if self.restore_entry(None, Some(draft), restored == 0, [0, 0]) {
                        if restored == 0 {
                            selected = self.active.get();
                        }
                        restored += 1;
                    }
                }
                if restored > 0 {
                    self.select(selected);
                }
            } else if answer == IDNO {
                for draft in drafts.values() {
                    recovery::remove(Some(&draft.record));
                }
                recovery::remove(manifest().as_deref());
                self.session.saved.take();
            } else {
                self.session.deferred.set(true);
            }
        }
        self.session.ready.set(true);
    }

    fn restore_entry(
        &self,
        original: Option<PathBuf>,
        draft: Option<recovery::Draft>,
        first: bool,
        flags: [u8; 2],
    ) -> bool {
        let (mut path, record, bytes) = if let Some(draft) = draft {
            (draft.original, Some(draft.record), draft.bytes)
        } else if let Some(path) = original {
            let Ok(bytes) = fs::read(&path) else {
                return false;
            };
            (Some(path), None, bytes)
        } else {
            (None, None, Vec::new())
        };
        let Ok((text, format)) = document::decode(&bytes) else {
            return false;
        };
        let mut identity = path.as_ref().and_then(|path| fs::canonicalize(path).ok());
        if path
            .as_ref()
            .is_some_and(|path| self.tab_for_path(path, identity.as_deref()).is_some())
        {
            if record.is_none() {
                return false;
            }
            path = None;
            identity = None;
        }
        let document = Document {
            path,
            identity,
            format,
            saved_bytes: record.is_none().then_some(bytes),
            mode: flags[0].min(15) as usize,
            pinned: flags[1] != 0,
            ..Default::default()
        };
        let loaded = if first {
            self.replace_loaded(0, &text, document, record.as_deref())
        } else {
            self.add_loaded(&text, document, record.as_deref())
        };
        if loaded && record.is_some() {
            let index = self.active.get();
            {
                let mut tabs = self.tabs.borrow_mut();
                tabs[index].dirty = true;
                tabs[index].draft = record;
            }
            self.update_label(index);
        }
        loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_keeps_unusual_names_and_blank_tabs() {
        let app = App::default();
        let path = PathBuf::from(r"C:\Notas á\prueba 🦀.txt");
        let mut tabs = app.tabs.borrow_mut();
        for file in [Some(path.clone()), None] {
            tabs.push(Tab {
                editor: 0,
                document: Document {
                    path: file,
                    mode: 3,
                    pinned: true,
                    ..Document::default()
                },
                dirty: false,
                draft: None,
                recovery_pending: false,
            });
        }
        drop(tabs);
        app.active.set(1);
        let bytes = app.manifest_bytes(true);
        let (clean, selected, entries) = read_manifest(&bytes).unwrap();
        assert!(clean);
        assert_eq!(selected, 1);
        assert_eq!(entries[0].original.as_ref(), Some(&path));
        assert!(entries[1].original.is_none());
        assert_eq!(entries[0].flags, [3, 1]);
        let mut prior = b"BlogRustTabs2\n".to_vec();
        prior.push(1);
        prior.extend(0u32.to_le_bytes());
        put_path(&mut prior, Some(&path));
        put_path(&mut prior, None);
        prior.extend(51i32.to_le_bytes());
        let legacy = read_manifest(&prior).unwrap().2;
        assert_eq!(legacy[0].cursor, 51);
        assert_eq!(legacy[0].flags, [0, 0]);
        assert!(read_manifest(&bytes[..bytes.len() - 1]).is_none());
    }
}
