//! Essais dans une vraie fenêtre : ils prennent la souris et le clavier. Prévenir la personne devant le PC,
//! puis `cargo test -p nexus-windows control::live -- --ignored --test-threads=1`.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};
use windows::core::w;

use super::*;

/// Fenêtre d'essai, fermée à l'abandon.
struct TestWindow {
    process: Child,
    folder: tempfile::TempDir,
    window: ControlledWindow,
    origin: POINT,
    /// Largeur affichée, en pixels, pour 400 demandés : l'écran peut agrandir la fenêtre.
    width: i32,
}

impl TestWindow {
    fn open() -> Self {
        // Comme NEXUS : de vrais pixels, pas ceux que Windows agrandit.
        // SAFETY: constante de Windows, sans pointeur vers notre mémoire.
        let _previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let folder = tempfile::tempdir().expect("dossier d'essai");
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/control/test_window.ps1");
        let mut process = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(script)
            .arg(folder.path().join("etat"))
            .spawn()
            .expect("fenêtre d'essai lancée");
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if folder.path().join("etat").exists() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
        // SAFETY: textes constants terminés par un zéro.
        let found = unsafe { FindWindowW(None, w!("NEXUS essai des gardes")) };
        let Ok(handle) = found else {
            process.kill().expect("essai arrêté");
            panic!("fenêtre d'essai introuvable");
        };
        let mut origin = POINT::default();
        // SAFETY: `origin` est une variable locale vivante pendant l'appel.
        assert!(unsafe { ClientToScreen(handle, &raw mut origin) }.as_bool());
        let mut area = RECT::default();
        // SAFETY: `area` est une variable locale vivante pendant l'appel.
        unsafe { GetClientRect(handle, &raw mut area) }.expect("taille lue");
        Self {
            process,
            folder,
            window: ControlledWindow::new(handle).expect("fenêtre pilotable"),
            origin,
            width: area.right,
        }
    }

    const fn point(&self, x: i32, y: i32) -> ScreenPoint {
        ScreenPoint {
            x: self.origin.x + x * self.width / 400,
            y: self.origin.y + y * self.width / 400,
        }
    }

    /// Texte, mot de passe et nombre de clics, une fois l'action arrivée.
    fn state(&self) -> String {
        std::thread::sleep(Duration::from_millis(300));
        std::fs::read_to_string(self.folder.path().join("etat")).expect("état écrit")
    }

    fn click(&self, x: i32, y: i32, watch: &UserWatch) -> Result<(), ControlError> {
        let point = self.point(x, y);
        let element = self.window.element_at(point)?;
        self.window.click(point, Button::Left, 1, &element, watch)
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        self.process.kill().expect("fenêtre d'essai fermée");
        self.process.wait().expect("fenêtre d'essai finie");
    }
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_write_in_the_field_when_nobody_touches_the_pc() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 50, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");

    // Act
    let written = test
        .window
        .write("Été à 12 € 👍, même <long> qu'un morceau", &field, &watch);

    // Assert
    assert_eq!(written, Ok(()));
    assert_eq!(
        test.state(),
        "Été à 12 € 👍, même <long> qu'un morceau||||0"
    );
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_replace_text_when_shortcut_selects_it() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 50, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");
    test.window
        .write("un", &field, &watch)
        .expect("texte écrit");
    let select_line = Stroke {
        key: Key::Home,
        ctrl: false,
        shift: true,
    };

    // Act
    let pressed = test.window.press(select_line, &field, &watch);
    test.window
        .write("deux", &field, &watch)
        .expect("texte écrit");

    // Assert
    assert_eq!((pressed, test.state()), (Ok(()), "deux||||0".to_owned()));
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_click_the_button_when_it_is_still_there() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    let button = test
        .window
        .element_at(test.point(100, 210))
        .expect("bouton lu");

    // Act
    let clicked = test.click(100, 210, &watch);

    // Assert
    assert_eq!((clicked, test.state()), (Ok(()), "||||1".to_owned()));
    assert_eq!(button.names, ["Suivant"]);
    assert_eq!(button.kind, ElementKind::Control);
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_write_nothing_when_field_is_a_password() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 147, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");

    // Act
    let written = test.window.write("secret", &field, &watch);

    // Assert
    assert_eq!(written, Err(ControlError::Password));
    assert_eq!(test.state(), "||||0");
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_refuse_click_when_point_is_outside_the_window() {
    // Arrange
    let test = TestWindow::open();

    // Act
    let element = test.window.element_at(test.point(-100, 50));

    // Assert
    assert_eq!(element.err(), Some(ControlError::Elsewhere));
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_stop_when_someone_else_moves_the_mouse() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 50, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");
    input::move_like_someone_else(40).expect("souris bougée");
    std::thread::sleep(Duration::from_millis(100));

    // Act
    let written = test.window.write("trop tard", &field, &watch);

    // Assert
    assert_eq!(written, Err(ControlError::UserActive));
    assert_eq!(test.state(), "||||0");
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_never_reach_the_password_when_enter_leads_to_it() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 112, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");
    let enter = Stroke {
        key: Key::Enter,
        ctrl: false,
        shift: false,
    };

    // Act
    let at_once = test.window.write("jean\nsecret", &field, &watch);
    test.window.press(enter, &field, &watch).expect("Entrée");
    std::thread::sleep(Duration::from_millis(200));
    let after = test.window.write("secret", &field, &watch);

    // Assert
    assert_eq!(at_once, Err(ControlError::Unsupported));
    assert_eq!(after, Err(ControlError::Password));
    assert_eq!(test.state(), "||||0");
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_choose_in_the_list_when_it_drops_down() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(300, 192, &watch).expect("liste ouverte");
    std::thread::sleep(Duration::from_millis(400));

    // Act
    let chosen = test.click(300, 227, &watch);

    // Assert
    assert_eq!(chosen, Ok(()));
    assert_ne!(test.state(), "||||0");
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_read_the_menu_when_right_click_opens_it() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    let point = test.point(100, 50);
    let field = test.window.element_at(point).expect("champ lu");
    test.window
        .click(point, Button::Right, 1, &field, &watch)
        .expect("menu ouvert");
    std::thread::sleep(Duration::from_millis(400));

    // Act
    let entry = test.window.element_at(test.point(130, 62));

    // Assert
    assert_eq!(entry.map(|entry| entry.kind), Ok(ElementKind::Control));
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_reach_the_button_when_aimed_from_the_picture() {
    // Arrange
    let test = TestWindow::open();
    let watch = test.window.take_over(|| false).expect("main prise");
    let half = |width: u32, height: u32| (width / 2, height / 2);
    let (image, frame) = test.window.picture(half, &watch).expect("image prise");
    let button = test.point(100, 210);

    // Act : le point de l'image le plus proche du bouton.
    let nearest = (0..image.width)
        .flat_map(|x| (0..image.height).map(move |y| (x, y)))
        .filter_map(|(x, y)| frame.at(x, y))
        .min_by_key(|point| (point.x - button.x).abs() + (point.y - button.y).abs())
        .expect("point trouvé");
    let element = test.window.element_at(nearest).expect("bouton lu");

    // Assert
    assert_eq!(element.names, ["Suivant"]);
    assert!(image.rgb.iter().any(|&value| value != 0));
}

#[test]
#[ignore = "prend la souris et le clavier"]
fn should_read_whole_field_when_written_in_pieces() {
    // Arrange
    let test = TestWindow::open();
    let watch = UserWatch::start().expect("surveillance");
    test.click(100, 50, &watch).expect("champ choisi");
    let field = test.window.focused(&watch).expect("champ lu");
    for piece in ["x.b", "at"] {
        test.window
            .write(piece, &field, &watch)
            .expect("texte écrit");
    }
    std::thread::sleep(Duration::from_millis(300));

    // Act
    let read = test.window.focused(&watch).expect("champ relu");

    // Assert
    assert_eq!(read.value.as_deref(), Some("x.bat"));
}
