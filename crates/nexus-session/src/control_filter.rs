//! Applications où NEXUS peut agir au clavier et à la souris (ADR-0023, D3) : moins que celles qu'il peut
//! ouvrir. Il ne choisit jamais : le profil coche dans cette liste.

use crate::app_filter::{is_offered, program_name};
use crate::apps::{AppSource, InstalledApp};

/// Accessoires de Windows sans danger à piloter.
const WINDOWS_PROGRAMS: &[&str] = &["calc", "charmap", "mspaint", "notepad", "write"];

/// Mots de passe, lanceurs de jeux, et logiciels où une frappe exécute des commandes.
const BLOCKED_PROGRAMS: &[&str] = &[
    // Mots de passe et codes
    "1password",
    "authy desktop",
    "bitwarden",
    "dashlane",
    "enpass",
    "keepass",
    "keepassxc",
    "keeperpasswordmanager",
    "lastpass",
    "nordpass",
    "proton pass",
    "protonpass",
    "roboform",
    // Jeux
    "battle.net",
    "battle.net launcher",
    "eadesktop",
    "ealauncher",
    "epicgameslauncher",
    "galaxyclient",
    "javaw",
    "minecraftlauncher",
    "riotclientservices",
    "robloxplayerbeta",
    "steam",
    "ubisoftconnect",
    "upc",
    // Navigateurs dont NEXUS ne sait pas lire l'adresse (D7) : seuls Chrome et Edge sont proposés
    "arc",
    "brave",
    "chromium",
    "comet",
    "dia",
    "firefox",
    "floorp",
    "iexplore",
    "librewolf",
    "maxthon",
    "opera",
    "opera_gx",
    "palemoon",
    "thorium",
    "tor browser",
    "vivaldi",
    "waterfox",
    "whale",
    "yandex",
    "browser",
    "zen",
    // Commandes et code
    "cmder",
    "conemu",
    "conemu64",
    "juliaup",
    "julia",
    "keeweb",
    "buttercup",
    "pwsafe",
    "mobaxterm",
    "putty",
    "rstudio",
    "securecrt",
    "termius",
    "thonny",
    "xshell",
    "hyper",
    "tabby",
    "alacritty",
    "wezterm-gui",
    "kitty",
    "mintty",
    "clion64",
    "code",
    "code - insiders",
    "emacs",
    "runemacs",
    "gvim",
    "vim",
    "vscodium",
    "codium",
    "warp",
    "cursor",
    "datagrip64",
    "devenv",
    "docker desktop",
    "eclipse",
    "goland64",
    "idea64",
    "phpstorm64",
    "postman",
    "pycharm64",
    "rider64",
    "rustrover64",
    "studio64",
    "sublime_text",
    "vmware",
    "virtualbox",
    "webstorm64",
    "windsurf",
    "zed",
    // NEXUS, et le contrôle d'un autre PC
    "anydesk",
    "nexus",
    "parsec",
    "rustdesk",
    "teamviewer",
];

/// Dossiers où les boutiques installent leurs jeux.
const GAME_FOLDERS: &[&str] = &[
    "\\steamapps\\",
    "\\epic games\\",
    "\\riot games\\",
    "\\gog games\\",
    "\\gog galaxy\\games\\",
    "\\ea games\\",
    "\\origin games\\",
    "\\ubisoft game launcher\\games\\",
    "\\xboxgames\\",
    "\\battle.net\\",
];

/// Fragments de noms de paquets du Store refusés, pour les mêmes raisons.
const BLOCKED_PACKAGE_WORDS: &[&str] = &[
    "1password",
    "authy",
    "bitwarden",
    "brave",
    "candycrush",
    "dashlane",
    "devhome",
    "duckduckgo",
    "enpass",
    "firefox",
    "game",
    "gaming",
    "immersivecontrolpanel",
    "keepass",
    "keeper",
    "king.com",
    "lastpass",
    "microsoft.windowsstore",
    "minecraft",
    "nordpass",
    "operasoftware",
    "proton",
    "quickassist",
    "remotedesktop",
    "roblox",
    "sechealthui",
    "solitaire",
    "thebrowsercompany",
    "visualstudio",
    "windows365",
    "xbox",
];

/// Vrai si le profil peut autoriser NEXUS à agir dans `app`.
#[must_use]
pub fn is_controllable(app: &InstalledApp) -> bool {
    if !is_offered(app) {
        return false;
    }
    match &app.source {
        // Les liens de jeux et l'Explorateur de fichiers ne désignent pas un programme.
        // Un raccourci avec options ouvre une partie d'un programme, comme un document : le cocher
        // autoriserait tout le programme.
        AppSource::Shortcut {
            target,
            has_arguments,
        } => !has_arguments && is_controllable_program(target),
        AppSource::Package { family } => {
            let family = family.to_lowercase();
            !BLOCKED_PACKAGE_WORDS
                .iter()
                .any(|word| family.contains(word))
        }
    }
}

fn is_controllable_program(target: &str) -> bool {
    let Some(program) = program_name(target) else {
        return false;
    };
    let folders = target.to_lowercase();
    if folders.split('\\').nth(1) == Some("windows") {
        return WINDOWS_PROGRAMS.contains(&program.as_str());
    }
    // Un jeu installé par Steam ou Epic se reconnaît à son dossier.
    let is_game = GAME_FOLDERS.iter().any(|folder| folders.contains(folder));
    !is_game && !BLOCKED_PROGRAMS.contains(&program.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(source: AppSource) -> InstalledApp {
        InstalledApp {
            id: "id".to_owned(),
            name: "Application".to_owned(),
            source,
        }
    }

    fn shortcut(target: &str) -> InstalledApp {
        app(AppSource::Shortcut {
            target: target.to_owned(),
            has_arguments: false,
        })
    }

    fn package(family: &str) -> InstalledApp {
        app(AppSource::Package {
            family: family.to_owned(),
        })
    }

    #[test]
    fn should_offer_when_application_is_ordinary() {
        // Arrange
        let apps = [
            shortcut(r"C:\Program Files\Paint.NET\paintdotnet.exe"),
            shortcut(r"C:\Windows\System32\notepad.exe"),
            shortcut(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            shortcut(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            package("Microsoft.WindowsNotepad_8wekyb3d8bbwe"),
        ];

        // Act
        let offered = apps.map(|app| is_controllable(&app));

        // Assert
        assert_eq!(offered, [true; 5]);
    }

    #[test]
    fn should_refuse_when_program_is_too_dangerous() {
        // Arrange : mots de passe, terminal, éditeur de code, jeu, bureau à distance, Explorateur, Steam.
        let apps = [
            r"C:\Program Files\Bitwarden\Bitwarden.exe",
            r"C:\Program Files\PowerShell\7\pwsh.exe",
            r"C:\Users\a\AppData\Local\Programs\Microsoft VS Code\Code.exe",
            r"D:\SteamLibrary\steamapps\common\Jeu\jeu.exe",
            r"C:\Windows\System32\mstsc.exe",
            "::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}",
            "steam://rungameid/730",
            r"D:\GOG Games\Jeu\jeu.exe",
            r"C:\Tools\cmder\Cmder.exe",
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            r"C:\Apps\Opera\opera.exe",
        ];

        // Act
        let offered = apps.map(|target| is_controllable(&shortcut(target)));

        // Assert
        assert_eq!(offered, [false; 11]);
    }

    #[test]
    fn should_refuse_when_shortcut_opens_part_of_a_program() {
        // Arrange
        let page = app(AppSource::Shortcut {
            target: r"C:\Program Files\Paint.NET\paintdotnet.exe".to_owned(),
            has_arguments: true,
        });

        // Act
        let offered = is_controllable(&page);

        // Assert
        assert!(!offered);
    }

    #[test]
    fn should_refuse_when_package_is_sensitive() {
        // Arrange
        let families = [
            "windows.immersivecontrolpanel_cw5n1h2txyewy",
            "Microsoft.SecHealthUI_8wekyb3d8bbwe",
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
            "Microsoft.4297127D64EC6_8wekyb3d8bbwe.Minecraft",
            "Microsoft.MicrosoftSolitaireCollection_8wekyb3d8bbwe",
        ];

        // Act
        let offered = families.map(|family| is_controllable(&package(family)));

        // Assert
        assert_eq!(offered, [false; 5]);
    }
}
