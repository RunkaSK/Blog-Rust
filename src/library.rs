use super::*;
use crate::session::{get_path, put_path};
use std::io::{self, Read};

const RECENT_LIMIT: usize = 12;
const CURSOR_LIMIT: usize = 100;

const CLEAR: u16 = 65535;
const STATE: &[u8] = b"BlogRustState1\n";

#[derive(Default)]
pub struct Library {
    files: RefCell<Vec<(PathBuf, i32)>>,
    saved: RefCell<Vec<u8>>,
    archive_error: Cell<bool>,
}

pub unsafe fn dropped_paths(drop: Handle) -> Vec<PathBuf> {
    let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
    let mut paths = Vec::new();
    for index in 0..count {
        let len = DragQueryFileW(drop, index, null_mut(), 0);
        if len == 0 || len > 32768 {
            continue;
        }
        let mut buf = vec![0; len as usize + 1];
        if DragQueryFileW(drop, index, buf.as_mut_ptr(), len + 1) == len {
            paths.push(PathBuf::from(OsString::from_wide(&buf[..len as usize])));
        }
    }
    DragFinish(drop);
    paths
}

fn state_path() -> io::Result<PathBuf> {
    Ok(appearance::data_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join("ventana-y-recientes.bin"))
}

fn read_number(data: &mut &[u8]) -> Option<i32> {
    let mut value = [0; 4];
    data.read_exact(&mut value).ok()?;
    Some(i32::from_le_bytes(value))
}

fn placement() -> WindowPlacement {
    WindowPlacement {
        length: size_of::<WindowPlacement>() as u32,
        ..Default::default()
    }
}

fn history_dir() -> io::Result<PathBuf> {
    Ok(appearance::data_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join("Historial"))
}

fn versions() -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(history_dir()?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "version"))
        .collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    Ok(files)
}

fn archive(record: &Path, limit: usize) -> io::Result<()> {
    let dir = history_dir()?;
    fs::create_dir_all(&dir)?;
    let mut time = [0u16; 8];
    unsafe {
        GetLocalTime(&mut time);
    }
    let [year, month, _, day, hour, minute, second, millis] = time;
    let stamp =
        format!("{year:04}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}.{millis:03}");
    let id = record
        .file_stem()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_string_lossy();
    let target = dir.join(format!("{stamp}-{id}.version"));
    // Drafts are replaced atomically. A link retains the old content without a second write.
    if fs::hard_link(record, &target).is_err() {
        document::write(&target, &fs::read(record)?)?;
    }
    let mut groups = std::collections::HashMap::new();
    let mut size = 0u64;
    for old in versions()? {
        let amount = fs::metadata(&old)?.len();
        let count = groups
            .entry(recovery::group(&old).unwrap_or_else(|| old.clone()))
            .or_insert(0usize);
        if *count >= limit || amount + size > 100 * 1024 * 1024 {
            fs::remove_file(old)?;
        } else {
            size += amount;
            *count += 1;
        }
    }
    Ok(())
}

fn version_label(path: &Path) -> String {
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let date = filename.get(..19).unwrap_or("").replace('.', ":");
    let source = recovery::preview(path).unwrap_or_else(|| "Sin título".to_owned());
    format!("{date}    {source}")
}

impl App {
    pub(super) fn restore_window(&self) {
        let window = self.window.get();
        let data = state_path().and_then(fs::read).unwrap_or_default();
        if let Some(mut bytes) = data.strip_prefix(STATE) {
            if let [Some(left), Some(top), Some(right), Some(bottom), Some(maximized)] =
                std::array::from_fn(|_| read_number(&mut bytes))
            {
                let mut files = self.library.files.borrow_mut();
                while !bytes.is_empty() && files.len() < CURSOR_LIMIT {
                    let Some(Some(path)) = get_path(&mut bytes) else {
                        break;
                    };
                    let Some(cursor) = read_number(&mut bytes) else {
                        break;
                    };
                    if path.is_absolute() {
                        files.push((path, cursor.max(0)));
                    }
                }
                drop(files);
                if (480..=100000).contains(&right.saturating_sub(left))
                    && (300..=100000).contains(&bottom.saturating_sub(top))
                {
                    let mut pos = placement();
                    pos.normal = Rect {
                        left,
                        top,
                        right,
                        bottom,
                    };
                    pos.show = if maximized == 1 { 3 } else { 1 };
                    // Windows adjusts the workspace coordinates when a monitor is disconnected.
                    if self.options.get().window && unsafe { SetWindowPlacement(window, &pos) } != 0
                    {
                        return;
                    }
                }
            }
        }
        unsafe {
            ShowWindow(window, SW_SHOW);
        }
    }

    pub(super) fn save_state(&self) -> io::Result<()> {
        let mut pos = placement();
        if unsafe { GetWindowPlacement(self.window.get(), &mut pos) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut bytes = STATE.to_vec();
        let r = pos.normal;
        let maximized = pos.show == 3 || (pos.show == 2 && pos.flags & 2 != 0);
        for n in [r.left, r.top, r.right, r.bottom, i32::from(maximized)] {
            bytes.extend(n.to_le_bytes());
        }
        for index in 0..self.tabs.borrow().len() {
            self.remember_cursor(index);
        }
        for (path, cursor) in self.library.files.borrow().iter() {
            put_path(&mut bytes, Some(path));
            bytes.extend(cursor.to_le_bytes());
        }
        if *self.library.saved.borrow() != bytes {
            let path = state_path()?;
            fs::create_dir_all(path.parent().unwrap())?;
            document::write(&path, &bytes)?;
            self.library.saved.replace(bytes);
        }
        Ok(())
    }

    pub(super) fn remember_cursor(&self, index: usize) {
        let tabs = self.tabs.borrow();
        let tab = &tabs[index];
        if let Some(path) = tab.document.path.as_ref() {
            if let Some((_, caret)) = self
                .library
                .files
                .borrow_mut()
                .iter_mut()
                .find(|(file, _)| file == path)
            {
                *caret = editor::selection(tab.editor).end.max(0);
            }
        }
    }

    pub(super) fn restore_cursor(&self, cursor: i32) {
        let editor = self.active_editor();
        if !self.options.get().cursor || cursor == 0 {
            return;
        }
        let end = cursor.clamp(0, unsafe { GetWindowTextLengthW(editor) });
        editor::select_range(editor, editor::Selection { start: end, end });
    }

    pub(super) fn touch_recent(&self, path: &Path) -> i32 {
        let mut files = self.library.files.borrow_mut();
        let caret = files
            .iter()
            .position(|(file, _)| file == path)
            .map(|index| files.remove(index).1)
            .unwrap_or(0);
        files.insert(0, (path.to_owned(), caret));
        files.truncate(CURSOR_LIMIT);
        caret
    }

    fn library_menu(&self, labels: Vec<String>, clear: &str) -> u16 {
        let escaped: Vec<_> = labels
            .iter()
            .map(|label| label.replace('&', "&&"))
            .collect();
        let mut items: Vec<_> = escaped
            .iter()
            .enumerate()
            .map(|(i, label)| ((i + 1) as u16, label.as_str()))
            .collect();
        items.extend([(0, ""), (CLEAR, clear)]);
        let mut rect = Rect::default();
        unsafe {
            GetWindowRect(self.buttons.get()[0], &mut rect);
        }
        self.popup(rect.left, rect.bottom, &items)
    }

    pub(super) fn show_recents(&self) {
        let paths: Vec<_> = self
            .library
            .files
            .borrow()
            .iter()
            .take(RECENT_LIMIT)
            .map(|(path, _)| path.clone())
            .collect();
        if paths.is_empty() {
            self.message("Aún no hay archivos recientes.", MB_OK);
            return;
        }
        let labels = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        match self.library_menu(labels, "Limpiar lista") {
            CLEAR => {
                self.library.files.borrow_mut().clear();
                if self.save_state().is_err() {
                    self.error("No se pudo actualizar la lista de archivos recientes.");
                }
            }
            0 => {}
            id => {
                if let Some(path) = paths.get(id as usize - 1) {
                    self.open_files(vec![path.clone()]);
                }
            }
        }
    }

    pub(super) fn archive_draft(&self, record: &Path) {
        let failed = archive(record, self.options.get().versions as usize).is_err();
        if self.library.archive_error.replace(failed) != failed && failed {
            self.error("El borrador se guardó, pero no se pudo actualizar el historial.");
        }
    }

    pub(super) fn show_history(&self) {
        self.checkpoint();
        let Ok(files) = versions() else {
            self.error("No se pudo leer el historial.");
            return;
        };
        if files.is_empty() {
            self.message("Aún no hay versiones de borradores.", MB_OK);
            return;
        }
        let labels = files.iter().map(|file| version_label(file)).collect();
        match self.library_menu(labels, "Borrar historial…") {
            CLEAR => {
                let question = "¿Borrar las versiones del historial? Las pestañas y sus borradores actuales se conservarán.";
                if self.message(question, MB_YESNOCANCEL | MB_ICONWARNING) == IDYES {
                    for file in files {
                        if fs::remove_file(file).is_err() {
                            self.error("No se pudo borrar todo el historial.");
                            break;
                        }
                    }
                }
            }
            0 => {}
            id => {
                let Some(path) = files.get(id as usize - 1) else {
                    return;
                };
                let content = recovery::read(path.clone())
                    .and_then(|draft| document::decode(&draft.bytes).ok());
                let Some((text, format)) = content else {
                    self.error("No se pudo leer esta versión.");
                    return;
                };
                loop {
                    match self.choose(
                        self.buttons.get()[0],
                        &[
                            (1, "Restaurar en otra pestaña"),
                            (2, "Vista previa"),
                            (3, "Eliminar versión…"),
                        ],
                    ) {
                        1 => break,
                        2 => {
                            self.message(&text.chars().take(900).collect::<String>(), MB_OK);
                        }
                        3 => {
                            if self
                                .message("¿Eliminar esta versión?", MB_YESNOCANCEL | MB_ICONWARNING)
                                == IDYES
                                && fs::remove_file(path).is_err()
                            {
                                self.error("No se pudo eliminar.");
                            }
                            return;
                        }
                        _ => return,
                    }
                }
                if self.add_tab(
                    &text,
                    Document {
                        format,
                        ..Document::default()
                    },
                ) {
                    self.editor_changed(self.active_editor());
                } else {
                    self.error("No se pudo abrir esta versión.");
                }
            }
        }
    }
}
