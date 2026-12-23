//! Applications que NEXUS accepte d'ouvrir (ADR-0017) : programmes, applications du Store et jeux
//! Steam ou Epic, sans les interpréteurs de commandes, les outils d'administration, les
//! désinstalleurs ni les liens web. Le profil peut en bloquer d'autres dans ses réglages.

use nexus_agent::confirmation::is_hidden_character;

use crate::apps::{AppSource, InstalledApp};

/// Longueur maximale d'un nom proposé : il sera montré à l'utilisateur et au modèle.
const MAX_NAME_CHARS: usize = 100;

/// Accessoires du dossier de Windows. Tout autre programme de ce dossier est refusé : il
/// contient les interpréteurs de commandes et les outils d'administration.
const ALLOWED_WINDOWS_PROGRAMS: &[&str] = &[
    "calc",
    "charmap",
    "livecaptions",
    "magnify",
    "mspaint",
    "mstsc",
    "narrator",
    "notepad",
    "osk",
    "snippingtool",
    "voiceaccess",
    "write",
];

/// Explorateur de fichiers, que Windows désigne par un identifiant et non par un programme.
const FILE_EXPLORER: &str = "::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}";

/// Programmes installés ailleurs qui exécutent des commandes ou du code qu'on leur donne.
const BLOCKED_PROGRAMS: &[&str] = &[
    "alacritty",
    "appvlp",
    "bash",
    "bun",
    "clang64",
    "cmd",
    "conemu",
    "conemu64",
    "cscript",
    "deno",
    "explorer",
    "ghostty",
    "git-bash",
    "git-cmd",
    "hyper",
    "installutil",
    "java",
    "kitty",
    "mingw32",
    "mingw64",
    "mintty",
    "mmc",
    "mobaxterm",
    "msbuild",
    "mshta",
    "msiexec",
    "msys2",
    "node",
    "nu",
    "openconsole",
    "perl",
    "php",
    "plink",
    "powershell",
    "powershell_ise",
    "putty",
    "pwsh",
    "py",
    "pyw",
    "regedit",
    "ruby",
    "rundll32",
    "setup",
    "sh",
    "ssh",
    "tabby",
    "ucrt64",
    "wezterm",
    "wezterm-gui",
    "windowsterminal",
    "wscript",
    "wsl",
    "wslsettings",
    "wt",
];

/// Débuts de noms de programmes : une version peut suivre (`python3.14`, `unins000`).
const BLOCKED_PROGRAM_PREFIXES: &[&str] = &["autohotkey", "python", "unins"];

/// Fragments de noms de paquets qui ouvrent un interpréteur de commandes.
const BLOCKED_PACKAGE_WORDS: &[&str] = &[
    "alpine",
    "canonicalgrouplimited",
    "debian",
    "fedora",
    "kalilinux",
    "linux",
    "oracle",
    "pengwin",
    "powershell",
    "python",
    "suse",
    "sysinternals",
    "terminal",
    "ubuntu",
    "whitewaterfoundry",
];

/// Mots qui désignent un désinstalleur, dont le programme porte souvent un nom quelconque.
const UNINSTALLER_WORDS: &[&str] = &[
    "uninstall",
    "désinstall",
    "desinstall",
    "supprimer",
    "remove",
    "maintenancetool",
];

/// Dit si NEXUS propose `app` parmi les applications à ouvrir.
pub(crate) fn is_offered(app: &InstalledApp) -> bool {
    has_plain_name(&app.name) && !is_uninstaller(&app.name) && opens_allowed_program(app)
}

fn has_plain_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name
            .chars()
            .any(|character| character.is_control() || is_hidden_character(character))
}

fn is_uninstaller(name: &str) -> bool {
    let name = name.to_lowercase();
    UNINSTALLER_WORDS.iter().any(|word| name.contains(word))
}

fn opens_allowed_program(app: &InstalledApp) -> bool {
    match &app.source {
        // Bureau à distance avec options : le raccourci se connecterait à un serveur choisi.
        AppSource::Shortcut {
            target,
            has_arguments: true,
        } if program_name(target).as_deref() == Some("mstsc") => false,
        AppSource::Shortcut { target, .. } => is_allowed_target(target),
        AppSource::Package { family } => is_allowed_package(family),
    }
}

fn is_allowed_target(target: &str) -> bool {
    if is_game_link(target) || target.eq_ignore_ascii_case(FILE_EXPLORER) {
        return true;
    }
    if !is_local_path(target) {
        return false;
    }
    let Some(program) = program_name(target) else {
        return false;
    };
    if is_in_windows_folder(target) {
        return ALLOWED_WINDOWS_PROGRAMS.contains(&program.as_str());
    }
    !is_blocked_program(&program)
}

/// Raccourci d'un jeu Steam ou Epic : il lance le jeu, rien d'autre.
fn is_game_link(target: &str) -> bool {
    if let Some(game) = target.strip_prefix("steam://rungameid/") {
        // Un jeu ajouté à la main porte un numéro de 64 bits et peut lancer n'importe quoi.
        return game.chars().all(|digit| digit.is_ascii_digit()) && game.parse::<u32>().is_ok();
    }
    let Some(game) = target.strip_prefix("com.epicgames.launcher://apps/") else {
        return false;
    };
    let Some((id, options)) = game.split_once('?') else {
        return false;
    };
    let is_id = |letter: char| letter.is_ascii_alphanumeric() || "%-_.".contains(letter);
    !id.is_empty()
        && id.chars().all(is_id)
        && options.split('&').any(|option| option == "action=launch")
        && options
            .split('&')
            .all(|option| matches!(option, "action=launch" | "silent=true" | "silent=false"))
}

/// Chemin complet sur un disque du PC (`C:\…`), sans détour ni caractère caché : ni lien, ni
/// partage réseau, ni forme qui contournerait le contrôle du dossier de Windows.
fn is_local_path(target: &str) -> bool {
    let mut start = target.chars();
    let on_drive = start
        .next()
        .is_some_and(|drive| drive.is_ascii_alphabetic())
        && start.as_str().starts_with(":\\")
        && !start.as_str().starts_with(":\\\\");
    on_drive
        && !target.contains('/')
        && !target.split('\\').any(|part| part == ".." || part == ".")
        && !target
            .chars()
            .any(|character| character.is_control() || is_hidden_character(character))
}

/// Vrai pour `X:\Windows\…`, quel que soit le disque.
fn is_in_windows_folder(target: &str) -> bool {
    target
        .split('\\')
        .nth(1)
        .is_some_and(|folder| folder.eq_ignore_ascii_case("windows"))
}

/// Nom du programme visé, sans dossier ni extension ; rien si la cible n'est pas un `.exe`.
pub(crate) fn program_name(target: &str) -> Option<String> {
    let target = target.to_lowercase();
    let file = target.rsplit(['\\', '/']).next()?;
    file.strip_suffix(".exe").map(str::to_owned)
}

fn is_blocked_program(program: &str) -> bool {
    BLOCKED_PROGRAMS.contains(&program)
        || BLOCKED_PROGRAM_PREFIXES
            .iter()
            .any(|prefix| program.starts_with(prefix))
        || UNINSTALLER_WORDS.iter().any(|word| program.contains(word))
}

fn is_allowed_package(family: &str) -> bool {
    let family = family.to_lowercase();
    !BLOCKED_PACKAGE_WORDS
        .iter()
        .any(|word| family.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(name: &str, target: &str) -> InstalledApp {
        InstalledApp {
            id: "id".to_owned(),
            name: name.to_owned(),
            source: AppSource::Shortcut {
                target: target.to_owned(),
                has_arguments: false,
            },
        }
    }

    fn store(family: &str) -> InstalledApp {
        InstalledApp {
            id: "id".to_owned(),
            name: "Application".to_owned(),
            source: AppSource::Package {
                family: family.to_owned(),
            },
        }
    }

    /// Entrées de `targets` que le filtre propose.
    fn offered_among<'a>(targets: &[&'a str]) -> Vec<&'a str> {
        targets
            .iter()
            .copied()
            .filter(|target| is_offered(&desktop("Outil", target)))
            .collect()
    }

    #[test]
    fn should_offer_app_when_target_is_ordinary_program() {
        // Act
        let offered = is_offered(&desktop("Steam", r"C:\Program Files\Steam\Steam.exe"));

        // Assert
        assert!(offered);
    }

    #[test]
    fn should_offer_app_when_it_comes_from_the_store() {
        // Act
        let offered = is_offered(&store("Microsoft.WindowsCalculator_8wekyb3d8bbwe"));

        // Assert
        assert!(offered);
    }

    #[test]
    fn should_refuse_windows_tools_when_not_accessories() {
        // Arrange
        let targets = [
            r"C:\Windows\System32\cmd.exe",
            r"C:\WINDOWS\System32\WindowsPowerShell\v1.0\PowerShell.EXE",
            r"D:\Windows\regedit.exe",
            r"C:\Windows\System32\forfiles.exe",
            r"C:\Windows\System32\Taskmgr.exe",
            r"C:\Windows\System32\services.msc",
            "C:/Windows/System32/forfiles.exe",
            r"\\?\C:\Windows\System32\forfiles.exe",
            r"C:\Jeux\..\Windows\System32\forfiles.exe",
            r"C:\\Windows\System32\forfiles.exe",
        ];

        // Act
        let offered = offered_among(&targets);

        // Assert
        assert_eq!(offered, Vec::<&str>::new());
    }

    #[test]
    fn should_offer_accessory_when_in_windows_folder() {
        // Act
        let offered = is_offered(&desktop("Table", r"C:\Windows\System32\charmap.exe"));

        // Assert
        assert!(offered);
    }

    #[test]
    fn should_refuse_remote_desktop_when_shortcut_has_options() {
        // Arrange
        let mut app = desktop("Bureau", r"C:\Windows\System32\mstsc.exe");
        app.source = AppSource::Shortcut {
            target: r"C:\Windows\System32\mstsc.exe".to_owned(),
            has_arguments: true,
        };

        // Act
        let offered = is_offered(&app);

        // Assert
        assert!(!offered);
    }

    #[test]
    fn should_refuse_every_listed_interpreter_when_installed_elsewhere() {
        // Arrange
        let targets: Vec<String> = BLOCKED_PROGRAMS
            .iter()
            .chain(&["python3.14", "unins000"])
            .map(|program| format!(r"C:\Outils\{program}.exe"))
            .collect();
        let targets: Vec<&str> = targets.iter().map(String::as_str).collect();

        // Act
        let offered = offered_among(&targets);

        // Assert
        assert_eq!(offered, Vec::<&str>::new());
    }

    #[test]
    fn should_refuse_package_when_it_opens_a_shell() {
        // Arrange
        let families = [
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
            "Microsoft.PowerShell_8wekyb3d8bbwe",
            "MicrosoftCorporationII.WindowsSubsystemForLinux_8wekyb3d8bbwe",
            "CanonicalGroupLimited.Ubuntu24.04LTS_79rhkp1fndgsc",
        ];

        // Act
        let offered = families.iter().filter(|family| is_offered(&store(family)));

        // Assert
        assert_eq!(offered.count(), 0);
    }

    #[test]
    fn should_offer_games_and_file_explorer_when_listed() {
        // Arrange
        let targets = [
            "steam://rungameid/431960",
            "com.epicgames.launcher://apps/Fortnite?action=launch&silent=true",
            "::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}",
        ];

        // Act
        let offered = offered_among(&targets);

        // Assert
        assert_eq!(offered, targets);
    }

    #[test]
    fn should_refuse_link_when_it_does_not_start_a_game() {
        // Arrange
        let targets = [
            "steam://rungameid/",
            "steam://uninstall/431960",
            "steam://rungameid/14019326187932303360",
            "com.epicgames.launcher://apps/x?action=launch&cmd=y",
            "https://exemple.fr/outil.exe",
            r"\\serveur\partage\outil.exe",
            "C:\\Jeux\\jeu\u{202E}.exe",
            "steam://rungameid/1/../x",
            "com.epicgames.launcher://store/x",
            "::{2559A1F3-21D7-11D4-BDAF-00C04F60B9F0}",
        ];

        // Act
        let offered = offered_among(&targets);

        // Assert
        assert_eq!(offered, Vec::<&str>::new());
    }

    #[test]
    fn should_refuse_entry_when_it_is_a_link() {
        // Act
        let offered = is_offered(&desktop("Site", "https://nodejs.org/"));

        // Assert
        assert!(!offered);
    }

    #[test]
    fn should_refuse_uninstaller_when_only_its_name_tells() {
        // Act
        let offered = is_offered(&desktop("Désinstaller Jeu", r"C:\Jeu\setup.exe"));

        // Assert
        assert!(!offered);
    }

    #[test]
    fn should_refuse_app_when_name_hides_characters() {
        // Act
        let offered = is_offered(&desktop("Jeu\u{202E}exe", r"C:\Jeu\jeu.exe"));

        // Assert
        assert!(!offered);
    }
}
