//! Registre des outils, sérialisé dans la configuration figée d'une conversation (ADR-0004).

use std::collections::BTreeMap;

use nexus_core::{CapabilitySet, RiskLevel};
use serde_json::{Value, json};

use super::Tool;
use super::apps::app_tools;
use super::control::control_tools;
use super::files::file_tools;
use super::memory::memory_tools;
use super::notes::note_tools;
use super::reminders::reminder_tools;
use super::screen::screen_tools;
use super::tasks::task_tools;
use super::web::web_tools;
use crate::error::AgentError;
use crate::files::Computer;
use crate::plan;

/// Outils disponibles, triés par nom : leur liste sérialisée ne dépend pas de l'ordre
/// d'enregistrement, ce qui garde la configuration identique d'une conversation à l'autre.
pub(crate) struct ToolRegistry {
    tools: BTreeMap<&'static str, Box<dyn Tool>>,
    /// Propose aussi le plan, qui n'est pas un outil : il n'a aucun effet (ADR-0026).
    has_plan: bool,
}

impl ToolRegistry {
    /// Registre des outils donnés.
    pub(crate) fn new(tools: Vec<Box<dyn Tool>>) -> Result<Self, AgentError> {
        let mut registered = BTreeMap::new();
        for tool in tools {
            if registered.insert(tool.name(), tool).is_some() {
                return Err(AgentError::DuplicateTool);
            }
        }
        Ok(Self {
            tools: registered,
            has_plan: false,
        })
    }

    /// Registre des outils de NEXUS, qui agissent sur `computer`.
    pub(crate) fn standard(computer: &Computer) -> Result<Self, AgentError> {
        let registry = Self::new(
            memory_tools()
                .into_iter()
                .chain(note_tools())
                .chain(task_tools())
                .chain(reminder_tools())
                .chain(app_tools(&computer.apps))
                .chain(file_tools(&computer.files))
                .chain(web_tools())
                .chain(screen_tools(&computer.screen))
                .chain(control_tools(&computer.windows))
                .collect(),
        )?;
        Ok(Self {
            has_plan: true,
            ..registry
        })
    }

    /// Registre des outils de NEXUS, sans application ni fichier à atteindre.
    #[cfg(test)]
    pub(crate) fn without_computer() -> Self {
        Self::standard(&Computer::none()).expect("registre standard")
    }

    /// Registre sans outil.
    #[cfg(test)]
    pub(crate) const fn empty() -> Self {
        Self {
            tools: BTreeMap::new(),
            has_plan: false,
        }
    }

    /// Capacités qu'au moins un outil enregistré exerce.
    pub(crate) fn capabilities(&self) -> CapabilitySet {
        self.tools().fold(CapabilitySet::empty(), |set, tool| {
            set.with(tool.capability())
        })
    }

    /// Outils enregistrés, triés par nom.
    pub(crate) fn tools(&self) -> impl Iterator<Item = &dyn Tool> {
        self.tools.values().map(AsRef::as_ref)
    }

    /// Outil nommé `name`, s'il est enregistré.
    pub(crate) fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(AsRef::as_ref)
    }

    /// Liste des outils au format JSON du champ `tools` de l'API.
    ///
    /// `strict: true` fait garantir par l'API que l'entrée respecte le schéma. L'API n'accepte que 20
    /// outils stricts par requête et refuse tout au-delà : seuls ceux qui modifient quelque chose le
    /// sont. L'entrée de chaque outil est de toute façon validée par `prepare`. Le streaming
    /// anticipé des entrées (`eager_input_streaming`) est laissé de côté : il supprime cette
    /// validation.
    pub(crate) fn to_json(&self) -> String {
        let definitions: Vec<Value> = self
            .tools
            .values()
            .map(|tool| {
                json!({
                    "name": tool.name(),
                    "description": tool.description(),
                    "input_schema": tool.input_schema(),
                    "strict": tool.risk() != RiskLevel::Read,
                })
            })
            .chain(self.has_plan.then(plan::definition))
            .collect();
        Value::Array(definitions).to_string()
    }
}

/// Capacités que les outils de NEXUS exercent déjà : un profil ne peut pas en consentir
/// d'autres, qui n'auraient encore aucun effet (ADR-0015).
///
/// # Errors
///
/// [`AgentError::DuplicateTool`] si deux outils portent le même nom.
pub fn tooled_capabilities() -> Result<CapabilitySet, AgentError> {
    Ok(ToolRegistry::standard(&Computer::none())?.capabilities())
}

#[cfg(test)]
pub(crate) mod tests {
    use nexus_core::Capability;

    use super::*;
    use crate::tools::{PreparedCall, ToolError};

    /// Outil minimal, qui ne fait que se déclarer.
    pub(crate) struct NamedTool(pub(crate) &'static str);

    impl Tool for NamedTool {
        fn name(&self) -> &'static str {
            self.0
        }
        fn description(&self) -> &'static str {
            "Outil de test."
        }
        fn input_schema(&self) -> Value {
            json!({ "type": "object", "properties": {}, "additionalProperties": false })
        }
        fn risk(&self) -> RiskLevel {
            RiskLevel::Read
        }
        fn capability(&self) -> Capability {
            Capability::Memory
        }
        fn prepare(&self, _input: &Value) -> Result<Box<dyn PreparedCall>, ToolError> {
            Err(ToolError::NotFound)
        }
    }

    fn registry(names: &[&'static str]) -> ToolRegistry {
        let tools = names
            .iter()
            .map(|name| Box::new(NamedTool(name)) as Box<dyn Tool>)
            .collect();
        ToolRegistry::new(tools).expect("registre valide")
    }

    fn listed_names(registry: &ToolRegistry) -> Vec<String> {
        let json: Value = serde_json::from_str(&registry.to_json()).expect("JSON");
        json.as_array()
            .expect("liste")
            .iter()
            .map(|tool| tool["name"].as_str().expect("nom").to_owned())
            .collect()
    }

    #[test]
    fn should_list_tools_sorted_by_name_when_registered_out_of_order() {
        // Arrange
        let registry = registry(&["remember", "forget_memory", "search_memories"]);

        // Act
        let names = listed_names(&registry);

        // Assert
        assert_eq!(names, ["forget_memory", "remember", "search_memories"]);
    }

    #[test]
    fn should_serialize_identically_when_registry_built_twice() {
        // Arrange
        let first = registry(&["b", "a"]).to_json();

        // Act
        let second = registry(&["a", "b"]).to_json();

        // Assert
        assert_eq!(first, second);
    }

    #[test]
    fn should_reject_registry_when_name_registered_twice() {
        // Arrange
        let tools: Vec<Box<dyn Tool>> = vec![Box::new(NamedTool("a")), Box::new(NamedTool("a"))];

        // Act
        let result = ToolRegistry::new(tools);

        // Assert
        assert!(matches!(result, Err(AgentError::DuplicateTool)));
    }

    #[test]
    fn should_return_none_when_tool_name_unknown() {
        // Arrange
        let registry = registry(&["remember"]);

        // Act
        let tool = registry.get("delete_everything");

        // Assert
        assert!(tool.is_none());
    }

    #[test]
    fn should_list_every_tool_when_standard_registry_built() {
        // Arrange
        let registry = ToolRegistry::without_computer();

        // Act
        let names = listed_names(&registry);

        // Assert
        assert_eq!(
            names,
            [
                "add_task",
                "cancel_reminder",
                "create_file",
                "create_folder",
                "create_note",
                "delete_note",
                "delete_task",
                "edit_file",
                "forget_memory",
                "list_folder",
                "list_reminders",
                "list_tasks",
                "look_at_screen",
                "move_item",
                "open_application",
                "read_file",
                "read_web_page",
                "remember",
                "search_applications",
                "search_files",
                "search_memories",
                "search_notes",
                "search_web",
                "set_reminder",
                "set_task_done",
                "trash_item",
                "update_memory",
                "update_note",
                "update_task",
                "use_application",
                "update_plan"
            ]
        );
    }

    #[test]
    fn should_forbid_extra_properties_when_standard_tools_serialized() {
        // Arrange
        let registry = ToolRegistry::without_computer();

        // Act
        let json: Value = serde_json::from_str(&registry.to_json()).expect("JSON");

        // Assert
        for tool in json.as_array().expect("liste") {
            assert_eq!(tool["input_schema"]["additionalProperties"], false);
        }
    }

    #[test]
    fn should_serialize_empty_list_when_no_tool_registered() {
        // Arrange
        let registry = ToolRegistry::empty();

        // Act
        let json = registry.to_json();

        // Assert
        assert_eq!(json, "[]");
    }

    /// Noms des outils standard dont le champ `strict` vaut `strict`.
    fn names_where_strict_is(strict: bool) -> Vec<String> {
        let json = ToolRegistry::without_computer().to_json();
        let json: Value = serde_json::from_str(&json).expect("JSON");
        let tools = json.as_array().expect("liste").iter();
        tools
            .filter(|tool| tool["strict"] == strict)
            .map(|tool| tool["name"].as_str().expect("nom").to_owned())
            .collect()
    }

    #[test]
    fn should_stay_within_api_limit_when_strict_tools_counted() {
        // Arrange
        let api_limit = 20;

        // Act
        let strict = names_where_strict_is(true);

        // Assert
        assert!(strict.len() <= api_limit);
    }

    #[test]
    fn should_leave_only_reading_tools_unstrict_when_serialized() {
        // Arrange
        let expected = [
            "list_folder",
            "list_reminders",
            "list_tasks",
            "look_at_screen",
            "read_file",
            "read_web_page",
            "search_applications",
            "search_files",
            "search_memories",
            "search_notes",
            "search_web",
            "update_plan",
        ];

        // Act
        let unstrict = names_where_strict_is(false);

        // Assert
        assert_eq!(unstrict, expected);
    }

    #[test]
    fn should_not_stream_inputs_eagerly_when_serialized() {
        // Arrange
        let registry = ToolRegistry::without_computer();

        // Act
        let json = registry.to_json();

        // Assert
        assert!(!json.contains("eager_input_streaming"));
    }

    #[test]
    fn should_list_every_exercised_capability_when_standard_tools_registered() {
        // Arrange
        let expected = CapabilitySet::empty()
            .with(Capability::Memory)
            .with(Capability::Organization)
            .with(Capability::Applications)
            .with(Capability::Files)
            .with(Capability::Web)
            .with(Capability::Screen)
            .with(Capability::Input);

        // Act
        let capabilities = tooled_capabilities().expect("registre valide");

        // Assert
        assert_eq!(capabilities, expected);
    }
}
