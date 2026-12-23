//! Adresses du web que NEXUS garde, montre et ouvre.

/// Longueur maximale d'une adresse gardée, celle du schéma v10.
const MAX_URL_CHARS: usize = 2_048;

/// Caractères encodés dans une adresse : le guillemet sortirait de la ligne de commande du navigateur,
/// les autres feraient mal lire l'adresse dans la réponse.
const UNSAFE_IN_PATH: &[u8] = b"\"<>[\\]^`{|}";

/// Adresse `http` ou `https` à afficher et à ouvrir, en ASCII : les accents du chemin sont encodés.
/// Rien si son nom de site peut en imiter un autre : hors ASCII, ou précédé d'un identifiant.
pub(crate) fn web_address(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(host_end);
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':');
    if !matches!(scheme, "http" | "https") || !host.chars().all(is_plain) || !is_public(host) {
        return None;
    }
    // En minuscules : sa casse ne change pas le site, et ne doit pas pouvoir porter un message.
    let mut address = format!("{scheme}://{}", host.to_ascii_lowercase());
    for byte in path.bytes() {
        if byte.is_ascii_graphic() && !UNSAFE_IN_PATH.contains(&byte) {
            address.push(char::from(byte));
        } else {
            address.push_str(&format!("%{byte:02X}"));
        }
    }
    encode_last_mark(&mut address);
    (address.len() <= MAX_URL_CHARS).then_some(address)
}

/// Fins de nom réservées aux réseaux locaux ou aux essais.
const LOCAL_ENDINGS: [&str; 11] = [
    "localhost",
    "local",
    "localdomain",
    "lan",
    "home",
    "internal",
    "intranet",
    "corp",
    "arpa",
    "test",
    "invalid",
];

/// Site d'Internet, désigné par son nom : ni ce PC, ni un appareil du réseau local, ni une adresse IP.
fn is_public(host: &str) -> bool {
    let name = host.split(':').next().unwrap_or_default();
    let Some((site, ending)) = name.rsplit_once('.') else {
        return false;
    };
    let is_local = LOCAL_ENDINGS
        .iter()
        .any(|local| ending.eq_ignore_ascii_case(local))
        || name.to_ascii_lowercase().ends_with("fritz.box");
    !site.is_empty() && ending.starts_with(|c: char| c.is_ascii_alphabetic()) && !is_local
}

/// Encode un signe final que l'interface prendrait pour la ponctuation de la phrase
/// (`src/features/conversation/linkParts.ts`) : l'adresse cliquée doit rester celle enregistrée.
fn encode_last_mark(address: &mut String) {
    let count = |mark: char| address.matches(mark).count();
    let is_mark = match address.chars().last() {
        Some(')') => count(')') > count('('),
        Some(last) => ".,;:!?'*_".contains(last),
        None => false,
    };
    if is_mark && let Some(last) = address.pop() {
        address.push_str(&format!("%{:02X}", u32::from(last)));
    }
}

/// Dit si `text`, écrit par l'utilisateur, contient l'adresse `url`, déjà passée par [`web_address`].
pub(crate) fn mentions(text: &str, url: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "<>\"«»“”`|".contains(c))
        .flat_map(written_addresses)
        .any(|written| is_same(&written, url))
}

/// Nom de site d'une adresse, sans son port.
pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#', ':']).next().unwrap_or_default()
}

/// Adresses que peut désigner `word` : telle quelle, puis en retirant un à un les signes de ponctuation
/// qui la suivent. Un nom de site écrit seul (`lemonde.fr`) vaut une adresse `https`.
fn written_addresses(word: &str) -> Vec<String> {
    let lower = word.to_ascii_lowercase();
    let start = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| lower.find(scheme))
        .min();
    let is_bare = start.is_none();
    let mut written = match start {
        Some(start) => {
            let (scheme, rest) = word[start..].split_once("://").unwrap_or_default();
            format!("{}://{rest}", scheme.to_ascii_lowercase())
        }
        None => format!("https://{}", bare_site(word)),
    };
    let mut addresses = Vec::new();
    loop {
        let found = web_address(&written);
        addresses.extend(found.filter(|url| !(is_bare && is_file_name(host(url)))));
        if !written.ends_with(CLOSING) {
            return addresses;
        }
        written.pop();
    }
}

/// Partie de `word` qui peut être un nom de site : « d'example.com » et « (example.com » en contiennent un.
fn bare_site(word: &str) -> &str {
    let mut parts = word.split(['\'', '’']);
    let site = parts.find(|part| part.contains('.')).unwrap_or(word);
    site.trim_start_matches(['(', '[', '{', '*', '_'])
}

/// Extensions de fichiers qui sont aussi des domaines : `rapport.zip` écrit seul désigne un fichier, pas le
/// site que n'importe qui peut avoir enregistré sous ce nom.
fn is_file_name(host: &str) -> bool {
    ["zip", "mov", "md", "rs", "py", "sh", "pl", "ps"]
        .iter()
        .any(|extension| host.rsplit('.').next() == Some(extension))
}

const CLOSING: [char; 14] = [
    '.', ',', ';', ':', '!', '?', '…', ')', ']', '}', '\'', '’', '*', '_',
];

/// Même adresse : un `/` seul après le nom de site ne compte pas.
fn is_same(left: &str, right: &str) -> bool {
    without_root(left) == without_root(right)
}

/// Même page, que ses caractères soient encodés ou non : `%C3%A8`, `%c3%a8` et `è` se valent.
pub(super) fn is_same_page(left: &str, right: &str) -> bool {
    decoded(without_root(left)) == decoded(without_root(right))
}

/// Octets de `url`, séquences `%XX` remplacées.
fn decoded(url: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(url.len());
    let mut rest = url.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after.get(..2).filter(|_| first == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        if let Some(Ok(byte)) = code.map(|code| u8::from_str_radix(code, 16)) {
            bytes.push(byte);
            rest = &after[2..];
        } else {
            bytes.push(first);
            rest = after;
        }
    }
    bytes
}

fn without_root(url: &str) -> &str {
    match url.strip_suffix('/') {
        Some(site) if site.matches('/').count() == 2 => site,
        _ => url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://example.com/menu";

    #[test]
    fn should_find_address_when_user_wrote_it_in_a_sentence() {
        // Arrange
        let texts = [
            "Lis https://example.com/menu.",
            "Lis (https://Example.com/menu), merci",
            "l'adresse:https://example.com/menu",
            "voir <HTTPS://example.com/menu>",
            "regarde example.com/menu !",
            "Lis https://example.com/menu…",
            "Lis `https://example.com/menu`",
            "le menu d'example.com/menu",
        ];

        // Act
        let found = texts.map(|text| mentions(text, URL));

        // Assert
        assert_eq!(found, [true; 8]);
    }

    #[test]
    fn should_not_find_address_when_anything_was_added_or_changed() {
        // Arrange
        let urls = [
            "https://example.com/menu?secret=1",
            "https://example.com/menu/1234",
            "https://example.com/",
            "https://pirate.example.com/menu",
            "http://example.com/menu",
            "https://example.com/Menu",
        ];

        // Act
        let found = urls.map(|url| mentions("Lis https://example.com/menu", url));

        // Assert
        assert_eq!(found, [false; 6]);
    }

    #[test]
    fn should_find_address_when_its_last_parenthesis_precedes_a_mark() {
        // Arrange
        let url = web_address("https://fr.wikipedia.org/wiki/Mercure_(planète)").expect("adresse");
        let text = "(voir https://fr.wikipedia.org/wiki/Mercure_(planète)).";

        // Act
        let found = mentions(text, &url);

        // Assert
        assert!(found);
    }

    #[test]
    fn should_keep_outer_address_when_another_is_its_parameter() {
        // Arrange
        let text = "Lis http://example.com/r?u=https://pirate.example.org/x";
        let urls = [
            "http://example.com/r?u=https://pirate.example.org/x",
            "https://pirate.example.org/x",
        ];

        // Act
        let found = urls.map(|url| mentions(text, url));

        // Assert
        assert_eq!(found, [true, false]);
    }

    #[test]
    fn should_compare_pages_by_their_decoded_characters() {
        // Arrange
        let url = "https://example.com/m%C3%A8tre";
        let others = [
            "https://example.com/m%c3%a8tre",
            "https://example.com/metre",
        ];

        // Act
        let same = others.map(|other| is_same_page(other, url));

        // Assert
        assert_eq!(same, [true, false]);
    }

    #[test]
    fn should_not_take_file_name_for_a_site_when_written_alone() {
        // Arrange
        let text = "Ouvre rapport.zip et notes.md.";

        // Act
        let found = ["https://rapport.zip", "https://notes.md"].map(|url| mentions(text, url));

        // Assert
        assert_eq!(found, [false; 2]);
    }

    #[test]
    fn should_lower_site_name_when_its_case_varies() {
        // Act
        let address = web_address("https://eXamPle.com/Menu");

        // Assert
        assert_eq!(address.as_deref(), Some("https://example.com/Menu"));
    }

    #[test]
    fn should_ignore_final_slash_when_site_is_written_alone() {
        // Act
        let found = mentions("Va sur example.com", "https://example.com/");

        // Assert
        assert!(found);
    }

    #[test]
    fn should_not_take_mail_address_for_a_site_when_reading_text() {
        // Act
        let found = mentions("écris à lea@example.com", "https://example.com");

        // Assert
        assert!(!found);
    }

    #[test]
    fn should_return_site_name_when_address_has_port_and_path() {
        // Act
        let site = host("https://example.com:8080/a?b");

        // Assert
        assert_eq!(site, "example.com");
    }
}
