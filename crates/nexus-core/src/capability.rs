//! Capacités : les domaines où un profil autorise NEXUS à agir.
//!
//! Chaque outil appartient à une capacité. Une capacité que le profil n'a pas consentie est
//! refusée, même pour une simple lecture : une capture d'écran ne change rien au PC, mais touche à
//! la vie privée. Un nouveau profil consent à la mémoire, à l'organisation et aux applications ; les
//! autres capacités s'activent dans ses réglages, protégés par son PIN s'il en a un.

use crate::stored_code::UnknownCode;

/// Domaine d'action d'un outil.
///
/// Chaque valeur numérique est le rang du bit de la capacité dans un [`CapabilitySet`], que la
/// base enregistre : ces valeurs ne changent jamais, une nouvelle capacité prend la suivante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    /// Mémoire à long terme du profil.
    Memory = 0,
    /// Notes, tâches et rappels.
    Organization = 1,
    /// Fichiers des dossiers autorisés.
    Files = 2,
    /// Lancement et pilotage d'applications.
    Applications = 3,
    /// Recherche et lecture de pages web.
    Web = 4,
    /// Captures et lecture de l'écran.
    Screen = 5,
    /// Clavier et souris.
    Input = 6,
}

impl Capability {
    /// Toutes les capacités, dans l'ordre de déclaration.
    pub const ALL: [Self; 7] = [
        Self::Memory,
        Self::Organization,
        Self::Files,
        Self::Applications,
        Self::Web,
        Self::Screen,
        Self::Input,
    ];

    /// Code stocké : le rang du bit de la capacité, figé.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Capacité de code stocké `code`.
    ///
    /// # Errors
    ///
    /// [`UnknownCode`] si aucune capacité ne porte ce code.
    pub fn from_code(code: u8) -> Result<Self, UnknownCode> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.code() == code)
            .ok_or(UnknownCode)
    }

    const fn bit(self) -> u8 {
        1 << self.code()
    }
}

/// Ensemble de capacités consenties par un profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CapabilitySet(u8);

impl CapabilitySet {
    /// Ensemble vide : aucune capacité consentie.
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Consentement d'un nouveau profil : la mémoire, l'organisation et les applications, les
    /// capacités dont l'usage courant ne sort rien du PC sans demande. Les fichiers restent à
    /// cocher : leur contenu lu part vers l'API (ADR-0015, D2 ; ADR-0016 à 0018).
    #[must_use]
    pub const fn new_profile_default() -> Self {
        Self::empty()
            .with(Capability::Memory)
            .with(Capability::Organization)
            .with(Capability::Applications)
    }

    /// Indique si `capability` est consentie.
    #[must_use]
    pub const fn contains(self, capability: Capability) -> bool {
        self.0 & capability.bit() != 0
    }

    /// Renvoie l'ensemble augmenté de `capability`.
    #[must_use]
    pub const fn with(self, capability: Capability) -> Self {
        Self(self.0 | capability.bit())
    }

    /// Renvoie l'ensemble privé de `capability`.
    #[must_use]
    pub const fn without(self, capability: Capability) -> Self {
        Self(self.0 & !capability.bit())
    }

    /// Bits enregistrés en base.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Relit des bits enregistrés ; un bit sans capacité connue est refusé.
    ///
    /// # Errors
    ///
    /// [`UnknownCode`] si un bit ne correspond à aucune capacité.
    pub fn from_bits(bits: u8) -> Result<Self, UnknownCode> {
        let known = Capability::ALL
            .into_iter()
            .fold(0, |mask, capability| mask | capability.bit());
        if bits & !known == 0 {
            Ok(Self(bits))
        } else {
            Err(UnknownCode)
        }
    }

    /// Parcourt les capacités consenties, dans l'ordre de [`Capability::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Capability> {
        Capability::ALL
            .into_iter()
            .filter(move |capability| self.contains(*capability))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_leave_files_unchecked_when_profile_is_new() {
        // Arrange
        let set = CapabilitySet::new_profile_default();

        // Act
        let granted: Vec<Capability> = set.iter().collect();

        // Assert
        assert_eq!(
            granted,
            [
                Capability::Memory,
                Capability::Organization,
                Capability::Applications
            ]
        );
    }

    #[test]
    fn should_not_contain_screen_when_profile_is_new() {
        // Arrange
        let set = CapabilitySet::new_profile_default();

        // Act
        let contains = set.contains(Capability::Screen);

        // Assert
        assert!(!contains);
    }

    #[test]
    fn should_contain_capability_when_granted() {
        // Arrange
        let set = CapabilitySet::empty();

        // Act
        let granted = set.with(Capability::Input);

        // Assert
        assert!(granted.contains(Capability::Input));
    }

    #[test]
    fn should_not_contain_capability_when_revoked() {
        // Arrange
        let set = CapabilitySet::new_profile_default();

        // Act
        let revoked = set.without(Capability::Memory);

        // Assert
        assert!(!revoked.contains(Capability::Memory));
    }

    #[test]
    fn should_list_granted_capabilities_when_iterated() {
        // Arrange
        let set = CapabilitySet::empty()
            .with(Capability::Input)
            .with(Capability::Files);

        // Act
        let granted: Vec<Capability> = set.iter().collect();

        // Assert
        assert_eq!(granted, [Capability::Files, Capability::Input]);
    }

    #[test]
    fn should_be_empty_when_created_empty() {
        // Arrange
        let set = CapabilitySet::empty();

        // Act
        let count = set.iter().count();

        // Assert
        assert_eq!(count, 0);
    }

    #[test]
    fn should_round_trip_capability_when_code_read() {
        // Arrange
        let codes = Capability::ALL.map(Capability::code);

        // Act
        let read = codes.map(Capability::from_code);

        // Assert
        assert_eq!(read, Capability::ALL.map(Ok));
    }

    #[test]
    fn should_reject_capability_when_code_out_of_range() {
        // Arrange
        let code = 7;

        // Act
        let capability = Capability::from_code(code);

        // Assert
        assert_eq!(capability, Err(UnknownCode));
    }

    #[test]
    fn should_keep_stored_bits_when_profile_is_new() {
        // Arrange
        let set = CapabilitySet::new_profile_default();

        // Act
        let bits = set.bits();

        // Assert
        assert_eq!(bits, 0b0000_1011);
    }

    #[test]
    fn should_keep_stored_bit_when_input_is_granted() {
        // Arrange
        let set = CapabilitySet::empty();

        // Act
        let bits = set.with(Capability::Input).bits();

        // Assert
        assert_eq!(bits, 0b0100_0000);
    }

    #[test]
    fn should_return_bit_rank_when_capability_code_requested() {
        // Arrange
        let capability = Capability::Screen;

        // Act
        let code = capability.code();

        // Assert
        assert_eq!(code, 5);
    }

    #[test]
    fn should_round_trip_when_bits_are_known() {
        // Arrange
        let set = CapabilitySet::new_profile_default().with(Capability::Web);

        // Act
        let restored = CapabilitySet::from_bits(set.bits());

        // Assert
        assert_eq!(restored, Ok(set));
    }

    #[test]
    fn should_reject_bits_when_unknown_bit_set() {
        // Arrange
        let bits = 0b1000_0000;

        // Act
        let set = CapabilitySet::from_bits(bits);

        // Assert
        assert_eq!(set, Err(UnknownCode));
    }

    #[test]
    fn should_equal_empty_set_when_created_by_default() {
        // Arrange
        let expected = CapabilitySet::empty();

        // Act
        let set = CapabilitySet::default();

        // Assert
        assert_eq!(set, expected);
    }
}
