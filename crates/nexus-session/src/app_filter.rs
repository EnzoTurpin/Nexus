//! Applications que NEXUS accepte de proposer (ADR-0017) : des programmes et des applications du
//! Store, sans les interpréteurs de commandes, les outils d'administration, les désinstalleurs ni
//! les liens. Le filtre limite les choix risqués ; l'accord vient de l'utilisateur, qui coche
//! chaque application lui-même.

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
    "narrator",
    "notepad",
    "osk",
    "snippingtool",
    "voiceaccess",
    "write",
];

/// Programmes installés ailleurs qui exécutent des commandes ou du code qu'on leur donne.
const BLOCKED_PROGRAMS: &[&str] = &[
    "alacritty",
    "appvlp",
    "bash",
    "bun",
    "cmd",
    "conemu",
    "conemu64",
    "cscript",
    "deno",
    "explorer",
    "git-bash",
    "git-cmd",
    "hyper",
    "installutil",
    "java",
    "javaw",
    "kitty",
    "mintty",
    "mmc",
    "msbuild",
    "mshta",
    "msiexec",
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
    "wezterm",
    "wezterm-gui",
    "windowsterminal",
    "wscript",
    "wsl",
    "wslsettings",
    "wt",
];

/// Débuts de noms de programmes : une version peut suivre (`python3.14`, `unins000`).
const BLOCKED_PROGRAM_PREFIXES: &[&str] = &["python", "unins"];

/// Fragments de noms de paquets qui ouvrent un interpréteur de commandes.
const BLOCKED_PACKAGE_WORDS: &[&str] = &[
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
    "terminal",
    "ubuntu",
    "whitewaterfoundry",
];

/// Mots qui désignent un désinstalleur, dont le programme porte souvent un nom quelconque.
const UNINSTALLER_WORDS: &[&str] = &["uninstall", "désinstall", "desinstall"];

/// Dit si NEXUS propose `app` parmi les applications à autoriser.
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
        AppSource::Shortcut { target, .. } => is_allowed_target(target),
        AppSource::Package { family } => is_allowed_package(family),
    }
}

fn is_allowed_target(target: &str) -> bool {
    let Some(program) = program_name(target) else {
        return false;
    };
    if is_in_windows_folder(target) {
        return ALLOWED_WINDOWS_PROGRAMS.contains(&program.as_str());
    }
    !is_blocked_program(&program)
}

/// Vrai pour `X:\Windows\…`, quel que soit le disque.
fn is_in_windows_folder(target: &str) -> bool {
    target
        .split('\\')
        .nth(1)
        .is_some_and(|folder| folder.eq_ignore_ascii_case("windows"))
}

/// Nom du programme visé, sans dossier ni extension ; rien si la cible n'est pas un `.exe`.
fn program_name(target: &str) -> Option<String> {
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

    /// Entrées de `targets` que le filtre propose à tort.
    fn wrongly_offered<'a>(targets: &[&'a str]) -> Vec<&'a str> {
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
        ];

        // Act
        let offered = wrongly_offered(&targets);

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
    fn should_refuse_every_listed_interpreter_when_installed_elsewhere() {
        // Arrange
        let targets: Vec<String> = BLOCKED_PROGRAMS
            .iter()
            .chain(&["python3.14", "unins000"])
            .map(|program| format!(r"C:\Outils\{program}.exe"))
            .collect();
        let targets: Vec<&str> = targets.iter().map(String::as_str).collect();

        // Act
        let offered = wrongly_offered(&targets);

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
