import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { openProfile, typeMessage } from "./support/conversationScreen";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const PLAN = {
  kind: "plan",
  steps: [
    { text: "Lire tes notes", status: "done" },
    { text: "Les résumer", status: "doing" },
  ],
};

/** Demande envoyée, dont la réponse vient de montrer son plan. */
async function planned() {
  const turn = heldTurn();
  openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
  render(<App />);
  const { user } = await typeMessage("Résume mes notes");
  await user.keyboard("{Enter}");
  act(() => {
    turn.emit([PLAN]);
  });
  return { turn, user };
}

describe("PlanSteps", () => {
  it("should show each step with its state when NEXUS writes a plan", async () => {
    // Act
    await planned();

    // Assert
    const plan = await screen.findByRole("region", { name: "Plan de NEXUS" });
    const steps = within(plan).getAllByRole("listitem");
    expect(steps.map((step) => step.textContent)).toEqual([
      "faitLire tes notes",
      "en coursLes résumer",
    ]);
    expect(screen.getByTestId("plan-announcement").textContent).toBe("Étape 2 sur 2 : Les résumer");
  });

  it("should keep the plan and say why when the task reached its cap", async () => {
    // Arrange
    const { turn } = await planned();

    // Act
    act(() => {
      turn.finish("taskCapReached");
    });

    // Assert
    expect(await screen.findByText(/a déjà coûté 0,50 \$/u)).toBeTruthy();
    expect(screen.getByRole("region", { name: "Plan de NEXUS" })).toBeTruthy();
  });

  it("should not show a step as running when the turn is over", async () => {
    // Arrange
    const { turn } = await planned();

    // Act
    act(() => {
      turn.finish("cancelled");
    });

    // Assert
    expect(await screen.findByText("interrompu")).toBeTruthy();
    expect(screen.queryByText("en cours")).toBeNull();
  });

  it("should announce the end when every step is done", async () => {
    // Arrange
    const { turn } = await planned();
    const steps = PLAN.steps.map((step) => ({ ...step, status: "done" }));

    // Act
    act(() => {
      turn.emit([{ ...PLAN, steps }]);
    });

    // Assert
    expect(screen.getByTestId("plan-announcement").textContent).toBe("Plan terminé.");
  });

  it("should remove the plan when the next message is sent", async () => {
    // Arrange
    const { turn, user } = await planned();
    act(() => {
      turn.finish("completed");
    });
    await screen.findByRole("button", { name: "Envoyer" });

    // Act
    await user.type(screen.getByLabelText("Ton message"), "Merci{Enter}");

    // Assert
    expect(screen.queryByRole("region", { name: "Plan de NEXUS" })).toBeNull();
  });
});
