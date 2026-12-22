use ratatui::{
    Frame,
    layout::Rect,
    style::Color,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Padding, Paragraph, Wrap},
};

use crate::app::App;
use crate::i18n::Key;
use crate::theme::Theme;
use crate::ui::tabs::Tab;

/// Filas y columnas que ocupa el marco (borde + margen interior horizontal):
/// `height_for` y `render` tienen que descontar lo mismo para no cortar atajos.
const FRAME_ROWS: u16 = 2;
const FRAME_COLS: u16 = 4;

/// Marco de la barra: mismo borde que los paneles del tablero, para que no
/// quede pegada al recuadro principal, con un espacio de margen a cada lado.
/// Con un aviso activo el borde toma el color de su estado.
fn frame_block<'a>(theme: &Theme, border: Color) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.style_for_color(border))
        .padding(Padding::horizontal(1))
        .style(theme.base_style())
}

/// Barra inferior: capuchones de tecla contextuales según la sección y el
/// foco. Un aviso reciente la ocupa hasta la próxima tecla.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    if let Some((message, status)) = &app.toast {
        let line = Line::from(vec![
            Span::styled(app.t(Key::HbNotice), theme.plate_style(theme.color_for(*status))),
            Span::styled(format!(" {message}"), theme.style_for(*status)),
        ]);
        let block = frame_block(theme, theme.color_for(*status));
        frame.render_widget(Paragraph::new(line).wrap(Wrap { trim: true }).block(block), area);
        return;
    }
    frame.render_widget(Paragraph::new(Line::from(build_spans(app))).wrap(Wrap { trim: true }).block(frame_block(theme, theme.border)), area);
}

/// Tope de líneas de texto de la barra: el resto del alto es del tablero.
const MAX_LINES: u16 = 3;

/// Cuántas filas necesita la barra para no cortar atajos. Se acomoda pieza por
/// pieza, como el wrap: dividir el total de caracteres por el ancho ignora el
/// hueco que deja cada salto y, por una línea de menos, se perdía `Q`.
pub fn height_for(app: &App, width: u16) -> u16 {
    let usable = width.saturating_sub(FRAME_COLS).max(1) as usize;
    let lines = match &app.toast {
        Some((message, _)) => {
            let text = format!("{} {message}", app.t(Key::HbNotice));
            wrapped_lines(text.split_inclusive(' ').map(String::from), usable)
        }
        // Cada atajo son dos spans (capuchón + acción) que el wrap no separa.
        None => wrapped_lines(build_spans(app).chunks(2).map(|s| s.iter().map(|s| s.content.as_ref()).collect()), usable),
    };
    lines.min(MAX_LINES as usize) as u16 + FRAME_ROWS
}

/// Líneas que ocupan las piezas indivisibles `pieces` en `usable` columnas. El
/// espacio inicial se recorta al empezar una línea; los finales pueden quedar
/// afuera del ancho.
fn wrapped_lines(pieces: impl Iterator<Item = String>, usable: usize) -> usize {
    let mut lines = 1;
    let mut used = 0;
    for piece in pieces {
        let needed = piece.trim_end_matches(' ').chars().count();
        if used > 0 && used + needed > usable {
            lines += 1;
            used = 0;
        }
        let piece = if used == 0 { piece.trim_start_matches(' ') } else { &piece };
        used += piece.chars().count();
        // Una pieza más ancha que la barra se parte en varias líneas.
        let solid = piece.trim_end_matches(' ').chars().count();
        if solid > usable {
            lines += (solid - 1) / usable;
            used = (solid - 1) % usable + 1;
        }
    }
    lines
}

type Entry = (&'static str, Key, Color);

fn entries(app: &App) -> Vec<Entry> {
    let t = &app.theme;
    let (acc, ok, warn, err, info, sec) = (t.accent_primary, t.ok, t.warning, t.error, t.info, t.accent_secondary);
    let filtering = match app.active_tab {
        Tab::Workspace => app.ws.filter_editing,
        _ => app.repo.as_ref().is_some_and(|r| r.filter_editing),
    };
    if filtering {
        return vec![("ENTER", Key::HbApplyFilter, ok), ("ESC", Key::HbClearFilter, err)];
    }
    let repo = app.repo.as_ref();
    let mut v: Vec<Entry> = vec![("TAB", Key::HbView, sec), ("↑↓", Key::HbNav, sec)];
    match app.active_tab {
        Tab::Workspace => v.extend([
            ("ENTER", Key::HbOpen, acc),
            ("F", Key::HbFetch, info),
            ("⇧F", Key::HbFetchAll, info),
            ("P", Key::HbPull, ok),
            ("⇧P", Key::HbPullAll, ok),
            ("S", Key::HbSort, sec),
            ("D", Key::HbOnlyDirty, sec),
            ("/", Key::HbFilter, sec),
            ("!", Key::HbShell, sec),
        ]),
        Tab::Status if repo.is_some_and(|r| r.conflict.is_some()) => v.extend([
            ("O", Key::HbOurs, ok),
            ("T", Key::HbTheirs, info),
            ("B", Key::HbBoth, acc),
            ("U", Key::HbUnresolve, warn),
            ("ENTER", Key::HbWrite, ok),
            ("E", Key::HbEdit, sec),
            ("ESC", Key::HbBack, sec),
        ]),
        Tab::Status if repo.is_some_and(|r| r.diff_focus) => v.extend([
            ("SPACE", Key::HbLines, ok),
            ("A", Key::HbHunk, ok),
            ("V", Key::HbRange, sec),
            ("[ ]", Key::HbJumpHunk, sec),
            ("D", Key::HbDiscard, err),
            ("X", Key::HbToggleView, sec),
            ("ESC", Key::HbBack, sec),
        ]),
        Tab::Status => v.extend([
            ("SPACE", Key::HbStage, ok),
            ("A", Key::HbStageAll, ok),
            ("ENTER", Key::HbDiff, sec),
            ("C", Key::HbCommit, acc),
            ("⇧C", Key::HbCommitEditor, acc),
            ("⇧A", Key::HbAmend, warn),
            ("D", Key::HbDiscard, err),
            ("⇧D", Key::HbResetMenu, err),
            ("S", Key::HbStash, info),
            ("I", Key::HbIgnore, sec),
            ("E", Key::HbEdit, sec),
        ]),
        Tab::Commits if repo.is_some_and(|r| r.commit_files.is_some()) => v.extend([("PGUP/DN", Key::HbScroll, sec), ("ESC", Key::HbBack, sec)]),
        Tab::Commits => v.extend([
            ("ENTER", Key::HbFiles, sec),
            ("SPACE", Key::HbCheckout, acc),
            ("R", Key::HbReword, warn),
            ("⇧S", Key::HbSquash, warn),
            ("⇧F", Key::HbFixup, warn),
            ("D", Key::HbDrop, err),
            ("⇧J/⇧K", Key::HbMove, warn),
            ("I", Key::HbRebaseI, warn),
            ("⇧A", Key::HbAmendInto, warn),
            ("C", Key::HbCherry, info),
            ("⇧V", Key::HbRevert, info),
            ("X", Key::HbReset, err),
            ("N", Key::HbBranch, ok),
            ("T", Key::HbTag, ok),
            ("A", Key::HbAllBranches, sec),
            ("Y", Key::HbCopy, sec),
        ]),
        Tab::Branches => v.extend([
            ("SPACE", Key::HbCheckout, acc),
            ("ENTER", Key::HbLog, sec),
            ("N", Key::HbBranch, ok),
            ("D", Key::HbDelete, err),
            ("⇧R", Key::HbRename, sec),
            ("⇧M", Key::HbMerge, warn),
            ("R", Key::HbRebase, warn),
            ("U", Key::HbUpstream, info),
            ("⇧F", Key::HbFastForward, info),
        ]),
        Tab::Remotes => v.extend([
            ("N", Key::HbAdd, ok),
            ("F", Key::HbFetch, info),
            ("E", Key::HbUrl, sec),
            ("⇧R", Key::HbRename, sec),
            ("D", Key::HbDelete, err),
        ]),
        Tab::Stash => v.extend([
            ("SPACE", Key::HbApply, ok),
            ("G", Key::HbPop, ok),
            ("N", Key::HbBranch, info),
            ("S", Key::HbStash, info),
            ("D", Key::HbDelete, err),
        ]),
        Tab::Tags => v.extend([
            ("N", Key::HbTag, ok),
            ("SPACE", Key::HbCheckout, acc),
            ("ENTER", Key::HbLog, sec),
            ("⇧P", Key::HbPushTag, info),
            ("D", Key::HbDelete, err),
            ("⇧D", Key::HbDeleteRemote, err),
        ]),
        Tab::Worktrees => v.extend([
            ("ENTER", Key::HbOpen, acc),
            ("N", Key::HbAdd, ok),
            ("D", Key::HbDelete, err),
            ("X", Key::HbPrune, warn),
        ]),
        Tab::Reflog => v.extend([("SPACE", Key::HbCheckout, acc), ("N", Key::HbBranch, ok), ("X", Key::HbReset, err)]),
        Tab::SystemCheck => v.push(("F5", Key::HbRecheck, sec)),
        Tab::Overview => {}
    }
    if repo.is_some() && app.active_tab.needs_repo() {
        if !matches!(app.active_tab, Tab::Tags) {
            v.push(("P", Key::HbPull, ok));
            v.push(("⇧P", Key::HbPush, ok));
        }
        if !matches!(app.active_tab, Tab::Remotes) {
            v.push(("F", Key::HbFetch, info));
        }
        if repo.is_some_and(|r| r.snap.op != crate::git::model::OpState::None) {
            v.push(("M", Key::HbOpMenu, warn));
        }
        v.push((":", Key::HbCmd, sec));
    }
    v.extend([("L", Key::HbCmdLog, sec), ("H", Key::HbHelp, sec), ("Q", Key::HbQuit, err)]);
    v
}

fn build_spans(app: &App) -> Vec<Span<'static>> {
    entries(app).into_iter().flat_map(|(k, label, color)| [key(&app.theme, k, color), self::label(&app.theme, app.t(label))]).collect()
}

/// Espacio de no corte: el wrap de ratatui no parte líneas ahí, así cada
/// atajo (capuchón + acción, aunque la acción tenga varias palabras) queda
/// entero en una línea y sólo se corta entre atajos.
const NBSP: char = '\u{a0}';

fn key(theme: &Theme, text: &str, color: Color) -> Span<'static> {
    Span::styled(format!(" {text}{NBSP}"), theme.plate_style(color))
}

fn label(theme: &Theme, text: &str) -> Span<'static> {
    let glued = text.replace(' ', &NBSP.to_string());
    Span::styled(format!("{NBSP}{glued}  "), theme.label_style())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::i18n::Lang;
    use crate::setup::SystemCheckState;
    use crate::theme::Status;
    use ratatui::{Terminal, backend::TestBackend};
    use tokio::sync::mpsc;

    fn app() -> App {
        let (tx, _rx) = mpsc::channel(10);
        let config = Config::default();
        let check = SystemCheckState::new(config.ui.language, crate::deps::Probe::default());
        App::new(config, tx, check)
    }

    /// Líneas con texto al dibujar la barra con más alto que `MAX_LINES`.
    fn drawn_lines(app: &App, width: u16) -> usize {
        let mut terminal = Terminal::new(TestBackend::new(width, 8)).unwrap();
        terminal.draw(|f| render(f, f.area(), app)).unwrap();
        let buffer = terminal.backend().buffer();
        (1..7).filter(|&y| (1..width - 1).any(|x| !buffer[(x, y)].symbol().trim().is_empty())).count()
    }

    #[test]
    fn el_alto_coincide_con_el_wrap_real() {
        let mut app = app();
        for lang in [Lang::Es, Lang::En] {
            app.lang = lang;
            for tab in Tab::ALL {
                app.active_tab = tab;
                for width in 40..=220 {
                    let expected = drawn_lines(&app, width).min(MAX_LINES as usize) as u16 + FRAME_ROWS;
                    assert_eq!(height_for(&app, width), expected, "{tab:?} a {width} columnas");
                }
            }
        }
    }

    #[test]
    fn el_aviso_reserva_las_lineas_de_su_wrap() {
        let mut app = app();
        let message = "no se pudo escribir la configuración en /un/directorio/bastante/largo/config.toml: permiso denegado";
        app.toast = Some((message.into(), Status::Error));
        for width in 30..=160 {
            let expected = drawn_lines(&app, width).min(MAX_LINES as usize) as u16 + FRAME_ROWS;
            assert_eq!(height_for(&app, width), expected, "{width} columnas");
        }
    }
}
