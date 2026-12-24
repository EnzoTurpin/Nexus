//! Essais dans un vrai navigateur, avec un profil vide et une page servie par ce PC. Une fenêtre s'ouvre
//! devant les autres, sans toucher à la souris ni au clavier : `cargo test -p nexus-windows
//! control::browser_live -- --ignored --test-threads=1`.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command};
use std::time::Duration;

use super::browser::{children, part};
use super::element::with_automation;
use super::*;
use crate::screen::{applications, list_windows};

const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";

/// Page avec un cadre venu d'un autre site ; son bouton imite celui du navigateur.
const PAGE: &str = "<title>NEXUS essai</title><button class=ReloadButton>Suivant</button>\
     <iframe src='http://localhost:PORT/cadre' width=300 height=200></iframe>";
const FRAME: &str = "<title>Cadre</title><button>Dans le cadre</button>";

struct TestBrowser {
    process: Child,
    window: ControlledWindow,
    port: u16,
    _folder: tempfile::TempDir,
}

impl TestBrowser {
    fn open(program: &str) -> Self {
        let port = serve();
        let folder = tempfile::tempdir().expect("dossier d'essai");
        let address = |path: &str| format!("http://127.0.0.1:{port}/{path}");
        let process = Command::new(program)
            .arg(format!("--user-data-dir={}", folder.path().display()))
            .args(["--no-first-run", "--no-default-browser-check"])
            // Le premier onglet est celui qui s'affiche.
            .args([address("page?x=1"), address("autre")])
            .spawn()
            .expect("navigateur lancé");
        std::thread::sleep(Duration::from_secs(5));
        let windows = list_windows().expect("fenêtres listées");
        let window = applications(&windows)
            .filter_map(|window| ControlledWindow::new(window).ok())
            .find(|window| window.owner_id == process.id())
            .expect("fenêtre du navigateur");
        // La première lecture réveille la description des pages.
        window.pages().expect("première lecture");
        std::thread::sleep(Duration::from_secs(2));
        Self {
            process,
            window,
            port,
            _folder: folder,
        }
    }

    /// Partie de l'élément nommé `name`, ou de classe `name`.
    fn part_of(&self, name: &'static str) -> BrowserPart {
        let window = self.window.address();
        with_automation(move |automation, walker| {
            // SAFETY: objet COM vivant, sur le fil qui l'a créé.
            let root =
                unsafe { automation.ElementFromHandle(ControlledWindow::handle_at(window))? };
            let mut waiting = vec![root];
            while let Some(element) = waiting.pop() {
                // SAFETY: comme plus haut.
                let (named, class) = unsafe {
                    (
                        element.CurrentName()?.to_string(),
                        element.CurrentClassName()?.to_string(),
                    )
                };
                if named == name || class == name {
                    return part(&element, walker);
                }
                waiting.extend(children(walker, &element)?);
            }
            Err(ControlError::NoWindow)
        })
        .unwrap_or_else(|error| panic!("{name} : {error}"))
    }
}

impl Drop for TestBrowser {
    fn drop(&mut self) {
        self.process.kill().expect("navigateur fermé");
        self.process.wait().expect("navigateur fini");
        // Ses processus lâchent le dossier peu après.
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Sert [`PAGE`] et [`FRAME`] jusqu'à la fin du test.
fn serve() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port libre");
    let port = listener.local_addr().expect("adresse").port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // Le navigateur ouvre des connexions d'avance, et en abandonne.
            std::thread::spawn(move || answer(stream, port));
        }
    });
    port
}

fn answer(mut stream: TcpStream, port: u16) -> std::io::Result<()> {
    let mut request = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut request)?;
    let body = if request.starts_with("GET /cadre") {
        FRAME.to_owned()
    } else {
        PAGE.replace("PORT", &port.to_string())
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn check_browser(program: &str) {
    let test = TestBrowser::open(program);
    let page = format!("http://127.0.0.1:{}/page?x=1", test.port);
    let frame = format!("http://localhost:{}/cadre", test.port);

    // Seule la page affichée compte, pas celle de l'onglet caché.
    let pages = test.window.pages().expect("adresses lues");
    let web: Vec<_> = pages
        .iter()
        .filter(|page| page.starts_with("http"))
        .collect();
    assert_eq!(web, [&page]);
    assert_eq!(test.window.is_browser(), Ok(true));
    // Le bouton de la page porte la classe de celui du navigateur, sans en être un.
    assert!(test.part_of("Suivant") == BrowserPart::Page(vec![page.clone()]));
    assert!(test.part_of("Dans le cadre") == BrowserPart::Page(vec![frame, page]));
    assert!(test.part_of("OmniboxViewViews") == BrowserPart::AddressBar);
    assert!(test.part_of("BackForwardButton") == BrowserPart::Navigation);
    assert!(test.part_of("BrowserAppMenuButton") == BrowserPart::Other);
}

#[test]
#[ignore = "ouvre un navigateur"]
fn should_tell_page_from_toolbar_when_browser_is_edge() {
    check_browser(EDGE);
}

#[test]
#[ignore = "ouvre un navigateur"]
fn should_tell_page_from_toolbar_when_browser_is_chrome() {
    check_browser(CHROME);
}
