import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { reminderTime, taskDay } from "../../src/features/day/dayFormat";
import { DaySatellites } from "../../src/features/day/DaySatellites";
import { appBackend } from "./support/appBackend";
import { commandsSent, openProfile, typeMessage } from "./support/conversationScreen";
import { USAGE } from "./support/fixtures";
import { answer, type Handler, mockBackend, reject } from "./support/mockBackend";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.useRealTimers();
});

const TOMORROW = new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString();

const SUMMARY = {
  nextReminder: { text: "appeler Mamie", dueAt: TOMORROW },
  openTasks: 2,
  nextTaskDue: "2026-12-24",
};

function renderDay(overrides: Readonly<Record<string, Handler>>) {
  const calls = mockBackend(
    appBackend({
      [IPC_COMMANDS.daySummary]: answer(SUMMARY),
      [IPC_COMMANDS.monthlyUsage]: answer(USAGE),
      ...overrides,
    }),
  );
  return { calls, ...render(<DaySatellites paused={false} />) };
}

async function items(): Promise<string[]> {
  const list = await screen.findByRole("list", { name: "Repères du jour" });
  return within(list)
    .getAllByRole("listitem")
    .map((item) => item.textContent.replace(/\s/g, " "));
}

describe("DaySatellites", () => {
  it("should show the reminder, the tasks and the spend when all are known", async () => {
    // Arrange
    renderDay({});

    // Act
    const [reminder, tasks, budget] = await items();

    // Assert
    expect(reminder).toContain("appeler Mamie");
    expect(tasks).toBe("2 tâchesdont une le 24 décembre");
    expect(budget).toBe("9,00 $sur 15,00 $ ce mois-ci");
  });

  it("should only show the spend when nothing is planned", async () => {
    // Arrange
    renderDay({
      [IPC_COMMANDS.daySummary]: answer({ nextReminder: null, openTasks: 0, nextTaskDue: null }),
    });

    // Act
    const shown = await items();

    // Assert
    expect(shown).toHaveLength(1);
  });

  it("should keep the other marks when the spend cannot be read", async () => {
    // Arrange
    renderDay({ [IPC_COMMANDS.monthlyUsage]: reject({ code: "STORAGE" }) });

    // Act
    const shown = await items();

    // Assert
    expect(shown).toHaveLength(2);
  });

  it("should clear the marks when the session has closed", async () => {
    // Arrange
    let open = true;
    const closed: Handler = () => reject({ code: "NO_ACTIVE_PROFILE" })(undefined);
    renderDay({
      [IPC_COMMANDS.daySummary]: (args) => (open ? SUMMARY : closed(args)),
      [IPC_COMMANDS.monthlyUsage]: (args) => (open ? USAGE : closed(args)),
    });
    await items();
    open = false;

    // Act
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });

    // Assert
    await waitFor(() => {
      expect(screen.queryByRole("list", { name: "Repères du jour" })).toBeNull();
    });
  });

  it("should read the marks again when a turn ends", async () => {
    // Arrange
    const turn = heldTurn();
    const calls = openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
    render(<App />);
    const { user } = await typeMessage("Rappelle-moi le gâteau");
    await user.keyboard("{Enter}");
    await screen.findByRole("button", { name: "Arrêter" });
    const before = commandsSent(calls, IPC_COMMANDS.daySummary);

    // Act
    act(() => {
      turn.finish("completed");
    });

    // Assert
    await waitFor(() => {
      expect(commandsSent(calls, IPC_COMMANDS.daySummary)).toBe(before + 1);
    });
  });

  it("should read the marks again when the settings are closed", async () => {
    // Arrange
    const calls = openProfile();
    render(<App />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Réglages" }));
    const before = commandsSent(calls, IPC_COMMANDS.daySummary);

    // Act
    await user.click(screen.getByRole("button", { name: "Retour à la conversation" }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.daySummary)).toBe(before + 1);
  });

  it("should read the marks again when the shown reminder is due", async () => {
    // Arrange
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const dueAt = new Date(Date.now() + 60_000).toISOString();
    const { calls } = renderDay({
      [IPC_COMMANDS.daySummary]: answer({ ...SUMMARY, nextReminder: { text: "four", dueAt } }),
    });
    await items();
    const before = commandsSent(calls, IPC_COMMANDS.daySummary);

    // Act
    await act(() => vi.advanceTimersByTimeAsync(62_000));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.daySummary)).toBe(before + 1);
  });
});

describe("dayFormat", () => {
  const NOW = new Date("2026-12-23T12:00:00Z");

  it("should give the hour alone when the reminder is today", () => {
    // Act
    const time = reminderTime("2026-12-23T18:00:00Z", NOW);

    // Assert
    expect(time).toBe("19:00");
  });

  it("should add the day when the reminder falls after midnight in Paris", () => {
    // Act
    const time = reminderTime("2026-12-23T23:30:00Z", NOW);

    // Assert
    expect(time).toMatch(/^24 déc\.?,? .*00:30$/);
  });

  it("should give nothing when the instant is unreadable", () => {
    // Act
    const time = reminderTime("bientôt", NOW);

    // Assert
    expect(time).toBeNull();
  });

  it("should give nothing when the task date is unreadable", () => {
    // Act
    const day = taskDay("un jour");

    // Assert
    expect(day).toBeNull();
  });
});
