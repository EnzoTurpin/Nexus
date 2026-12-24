//! Plan d'une demande en plusieurs étapes (ADR-0026) : Claude l'écrit, l'utilisateur le voit et le
//! suit. Il n'a aucun effet : ce n'est ni un outil du registre, ni une action à consigner.

use std::fmt;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::ToolError;
use crate::tools::text::checked_text;

/// Nom de l'outil envoyé à l'API.
pub(crate) const PLAN_TOOL: &str = "update_plan";

const MAX_STEPS: usize = 10;
const MAX_STEP_CHARS: usize = 120;

const DESCRIPTION: &str = "Montre à la personne ton plan pour une demande qui a au moins trois étapes \
d'action, et tiens-le à jour. Appelle-le d'abord avec toutes les étapes, puis chaque fois qu'une étape \
commence ou finit, dans la même réponse que l'action suivante. \
Mets-le à jour une dernière fois avant ta réponse finale. Envoie toujours la liste complète, avec \
une seule étape en cours. N'annonce « done » qu'une fois l'étape vraiment faite ; « dropped » pour une \
étape abandonnée. Pas de plan pour une question ou une action simple. Le plan ne remplace aucun accord.";

/// Où en est une étape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Todo,
    Doing,
    Done,
    Dropped,
}

/// Étape du plan. Elle cite la demande de l'utilisateur : son texte n'est jamais journalisé.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanStep {
    pub text: String,
    pub status: StepStatus,
}

impl fmt::Debug for PlanStep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PlanStep({:?})", self.status)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    steps: Vec<PlanStep>,
}

/// Définition de l'outil pour le champ `tools` de l'API.
pub(crate) fn definition() -> Value {
    json!({
        "name": PLAN_TOOL,
        "description": DESCRIPTION,
        "input_schema": {
            "type": "object",
            "properties": {
                "steps": {
                    "type": "array",
                    "description": "De 2 à 10 étapes, dans l'ordre.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "text": {
                                "type": "string",
                                "description": "Ce que fait l'étape, en 120 caractères au plus."
                            },
                            "status": {
                                "type": "string",
                                "enum": ["todo", "doing", "done", "dropped"]
                            }
                        },
                        "required": ["text", "status"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["steps"],
            "additionalProperties": false
        },
        "strict": false,
    })
}

/// Étapes lues dans l'entrée de l'appel, sans caractère caché.
pub(crate) fn read_plan(input: &Value) -> Result<Vec<PlanStep>, ToolError> {
    let Input { steps } = Input::deserialize(input)
        .map_err(|_| ToolError::InvalidInput("le plan ne respecte pas le schéma de l'outil"))?;
    if !(2..=MAX_STEPS).contains(&steps.len()) {
        return Err(ToolError::InvalidInput("un plan a de 2 à 10 étapes"));
    }
    steps
        .into_iter()
        .map(|PlanStep { text, status }| {
            let text = checked_text(&text, MAX_STEP_CHARS, "une étape a 120 caractères au plus")?;
            Ok(PlanStep { text, status })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(count: usize, text: &str) -> Value {
        let step = json!({ "text": text, "status": "todo" });
        json!({ "steps": vec![step; count] })
    }

    #[test]
    fn should_read_steps_when_plan_is_valid() {
        // Arrange
        let input = json!({ "steps": [
            { "text": "Lire le dossier", "status": "done" },
            { "text": "Ranger les photos", "status": "doing" },
        ] });

        // Act
        let plan = read_plan(&input).expect("plan lu");

        // Assert
        let statuses: Vec<StepStatus> = plan.iter().map(|step| step.status).collect();
        assert_eq!(statuses, [StepStatus::Done, StepStatus::Doing]);
    }

    #[test]
    fn should_refuse_plan_when_it_is_out_of_bounds() {
        // Arrange
        let inputs = [
            steps(1, "Seule"),
            steps(11, "De trop"),
            steps(2, "  "),
            steps(2, &"a".repeat(121)),
        ];

        // Act
        let refused = inputs
            .iter()
            .filter(|input| read_plan(input).is_err())
            .count();

        // Assert
        assert_eq!(refused, 4);
    }

    #[test]
    fn should_hide_text_when_step_debug_printed() {
        // Arrange
        let step = PlanStep {
            text: "secret de famille".to_owned(),
            status: StepStatus::Todo,
        };

        // Act
        let printed = format!("{step:?}");

        // Assert
        assert_eq!(printed, "PlanStep(Todo)");
    }
}
