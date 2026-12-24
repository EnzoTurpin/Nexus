//! Sites où une tâche se déroule dans un navigateur (ADR-0023, D7) : lesquels sont affichés, et ceux que NEXUS
//! refuse toujours.

use crate::web::address::{host, web_address};

/// Banques et sites de paiement connus. Leurs sous-domaines sont refusés aussi. La liste n'est pas complète :
/// ailleurs, l'accord donné pour le site reste la seule barrière.
const REFUSED: &str = "
    adyen.com airwallex.com alipay.com allianzbanque.fr americanexpress.com arkea.com aumax.com
    axabanque.fr banque-france.fr banquepopulaire.fr bankofamerica.com barclays.co.uk bbva.es bforbank.com
    binance.com bitpanda.com bitstamp.net blockchain.com bnpparibas bnpparibas.com bnpparibas.net bourse-direct.fr
    boursobank.com boursorama-banque.com boursorama.com braintreegateway.com bred.fr bunq.com bybit.com caisse-epargne.fr
    capitalone.com carrefour-banque.fr ccf.fr cashapp.com cetelem.fr chase.com checkout.com cic.fr citi.com
    cofidis.fr cofinoga.fr coinbase.com commerzbank.de credit-agricole.fr credit-cooperatif.coop
    credit-du-nord.fr creditmutuel.com creditmutuel.fr crypto.com degiro.fr deutsche-bank.de
    floa.fr fortuneo.fr getalma.eu gemini.com gocardless.com hellobank.fr helloasso.com
    hsbc.com hsbc.fr hsbc.co.uk ing.com ing.fr kraken.com klarna.com labanquepostale.fr lcl.fr ledger.com
    linxea.com lloydsbank.com lydia-app.com lyra.com ma-french-bank.fr mollie.com monabanq.com monetico-services.com moneygram.com
    monzo.com n26.com natixis.com nalo.fr natwest.com neteller.com nickel.eu okx.com oney.fr orangebank.fr
    pay.amazon.com pay.google.com paybox.com payzen.eu payments.google.com wallet.google.com paylib.fr payoneer.com paypal.com paypal.me
    paysafecard.com payplug.com qonto.com revolut.com revolut.me robinhood.com santander.com saxobank.com
    scalapay.com sg.fr shine.fr skrill.com societegenerale.com societegenerale.fr sofinco.fr sogenactif.com
    square.link squareup.com starlingbank.com stripe.com sumeria.eu sumup.com swile.co systempay.fr
    traderepublic.com ubs.com venmo.com wellsfargo.com westernunion.com wero-wallet.eu wise.com
    worldline-solutions.com worldpay.com yomoni.fr younited-credit.com zellepay.com";

/// Page vide d'un nouvel onglet, sans site.
const NEW_TABS: [&str; 3] = ["chrome://newtab", "chrome://new-tab-page", "edge://newtab"];

/// Nom d'un site écrit par l'utilisateur ou lu dans une adresse : en minuscules, sans `www.`. Rien s'il n'est pas
/// sur Internet, ou si son nom peut en imiter un autre.
#[must_use]
pub fn site_name(address: &str) -> Option<String> {
    let address = address.trim();
    let (scheme, rest) = address.split_once("://").unwrap_or(("https", address));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let place = &rest[..end];
    // « application:action » se lirait comme un site et son port.
    let port = place.rsplit_once(':').map_or("", |(_, port)| port);
    if !port.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let url = web_address(&format!("{}://{place}", scheme.to_ascii_lowercase()))?;
    let name = host(&url).trim_end_matches('.');
    let name = name.strip_prefix("www.").unwrap_or(name);
    name.contains('.').then(|| name.to_owned())
}

/// Sites affichés, d'après l'adresse de chaque page de la fenêtre ; aucun dans un nouvel onglet. Rien si une
/// adresse ne se lit pas, ou n'est pas celle d'un site d'Internet : fichier, PC, réseau local.
pub(super) fn shown(pages: &[String]) -> Option<Vec<String>> {
    let mut sites = Vec::new();
    let mut has_new_tab = false;
    for page in pages {
        if is_new_tab(page) {
            has_new_tab = true;
        } else if !is_internal(page) {
            sites.push(site_name(page)?);
        }
    }
    sites.sort();
    sites.dedup();
    (has_new_tab || !sites.is_empty()).then_some(sites)
}

pub(super) fn is_new_tab(page: &str) -> bool {
    NEW_TABS.iter().any(|tab| {
        page.strip_prefix(tab)
            .is_some_and(|rest| rest.is_empty() || rest == "/")
    })
}

/// Boîte du navigateur posée sur la page, sans rien de personnel. Les règles y refusent tout geste ; une autre
/// page interne, comme l'historique ou les réglages, arrête la tâche.
fn is_internal(page: &str) -> bool {
    page.starts_with("edge://sync-confirmation-dialog")
}

/// Vrai si NEXUS n'agit jamais sur `site` : banque, paiement, ou choix du profil dans `added`.
pub(super) fn is_refused(site: &str, added: &[String]) -> bool {
    let is_under = |parent: &str| {
        site.strip_suffix(parent)
            .is_some_and(|start| start.is_empty() || start.ends_with('.'))
    };
    REFUSED.split_whitespace().any(is_under) || added.iter().any(|parent| is_under(parent))
}

/// Vrai si un élément entouré de `pages` est hors de portée : dans le cadre d'un site refusé, comme un
/// paiement posé dans une boutique, ou dans une page du navigateur lui-même.
pub(super) fn holds_refused(pages: &[String], added: &[String]) -> bool {
    let Some(page) = pages.last() else {
        return true;
    };
    (site_name(page).is_none() && !is_new_tab(page))
        || pages.iter().any(|page| {
            let is_web = page.starts_with("http://") || page.starts_with("https://");
            let is_blank = page.starts_with("about:") || page.starts_with("blob:https://");
            match site_name(page) {
                Some(site) if is_web => is_refused(&site, added),
                _ => !is_blank && !is_new_tab(page),
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(addresses: &[&str]) -> Vec<String> {
        addresses.iter().map(|&page| page.to_owned()).collect()
    }

    #[test]
    fn should_name_site_when_address_is_public() {
        // Arrange
        let addresses = [
            "https://www.Exemple.com/a?b=http://autre.fr",
            "exemple.com",
            "https://exemple.com:8443/",
            "https://boutique.exemple.com#haut",
        ];

        // Act
        let names = addresses.map(|address| site_name(address).unwrap_or_default());

        // Assert
        assert_eq!(
            names,
            [
                "exemple.com",
                "exemple.com",
                "exemple.com",
                "boutique.exemple.com"
            ]
        );
    }

    #[test]
    fn should_name_nothing_when_address_can_mislead() {
        // Arrange
        let addresses = [
            "",
            "https://exemple.com@piege.fr/",
            "https://exеmple.com/",
            "http://192.168.1.1/",
            "http://localhost:3000/",
            "file:///C:/Users/a/note.html",
            "javascript:alert(1)",
            "data:text/html,exemple.com",
        ];

        // Act
        let named: Vec<_> = addresses
            .into_iter()
            .filter(|address| site_name(address).is_some())
            .collect();

        // Assert
        assert!(named.is_empty(), "{named:?}");
    }

    #[test]
    fn should_list_every_site_when_window_shows_several_pages() {
        // Act
        let sites = shown(&pages(&[
            "https://b.fr/1",
            "edge://sync-confirmation-dialog/",
            "https://a.fr/",
            "https://www.b.fr/2",
        ]));

        // Assert
        assert_eq!(sites, Some(pages(&["a.fr", "b.fr"])));
    }

    #[test]
    fn should_show_no_site_when_tab_is_new() {
        assert_eq!(shown(&pages(&["chrome://newtab/"])), Some(Vec::new()));
    }

    #[test]
    fn should_give_up_when_a_page_is_unreadable() {
        // Arrange
        let windows = [
            pages(&[]),
            pages(&["https://a.fr/", ""]),
            pages(&["https://a.fr/", "file:///C:/a.html"]),
            pages(&["chrome://settings/passwords"]),
            pages(&["chrome-error://chromewebdata/"]),
            pages(&["about:blank"]),
            pages(&["https://a.fr/", "chrome://history/"]),
        ];

        // Act
        let sites = windows.map(|window| shown(&window));

        // Assert
        assert_eq!(sites, [const { None }; 7]);
    }

    #[test]
    fn should_refuse_when_site_is_a_bank_or_added_by_the_profile() {
        // Arrange
        let added = pages(&["exemple.com"]);
        let sites = [
            "paypal.com",
            "secure.labanquepostale.fr",
            "mabanque.bnpparibas",
            "exemple.com",
            "a.exemple.com",
            "monexemple.com",
            "wikipedia.org",
        ];

        // Act
        let refused = sites.map(|site| is_refused(site, &added));

        // Assert
        assert_eq!(refused, [true, true, true, true, true, false, false]);
    }

    #[test]
    fn should_refuse_element_when_a_frame_around_it_is_refused() {
        // Arrange
        let places = [
            pages(&["https://js.stripe.com/v3", "https://boutique.fr/"]),
            pages(&["chrome-extension://abc/popup.html"]),
            pages(&["chrome-extension://abc/cadre.html", "https://a.fr/"]),
            pages(&["edge://settings/"]),
            pages(&[]),
            pages(&["about:srcdoc", "https://a.fr/"]),
            pages(&["https://video.fr/", "https://a.fr/"]),
        ];

        // Act
        let refused = places.map(|place| holds_refused(&place, &[]));

        // Assert
        assert_eq!(refused, [true, true, true, true, true, false, false]);
    }
}
