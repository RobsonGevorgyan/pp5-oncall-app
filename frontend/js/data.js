import { state, elements } from "./state.js";
import { api } from "./api.js";
import { syncCalendarTeams } from "./storage.js";
import { renderTeams } from "./render/teams.js";
import { renderMembers } from "./render/members.js";
import { renderCalendar } from "./render/calendar.js";
import { renderStats } from "./render/stats.js";
import { setLoggedIn, selectTeam } from "./ui.js";

export const loadMe = async () => {
  try {
    const user = await api("/api/me");
    setLoggedIn(user);
  } catch {
    setLoggedIn(null);
  }
};

export const loadTeams = async () => {
  const previousTeamId = state.selectedTeamId;
  state.teams = await api("/api/teams");

  if (!state.teams.find((t) => t.id === state.selectedTeamId)) {
    state.selectedTeamId = state.teams[0] ? state.teams[0].id : null;
  }

  syncCalendarTeams();
  elements.teamCount.textContent = state.teams.length;
  renderTeams();

  if (state.selectedTeamId !== previousTeamId) {
    await loadMembers(state.selectedTeamId);
  }

  renderStats();
  renderCalendar();
};

export const loadMembers = async (teamId) => {
  if (!teamId) {
    state.members = [];
  } else {
    state.members = await api(`/api/teams/${teamId}/members`);
  }
  elements.memberCount.textContent = state.members.length;
  renderMembers();
};

export const loadAllRotations = async () => {
  state.allRotations = await api("/api/rotations");
  renderCalendar();
  renderStats();
};

export const bootstrapData = async () => {
  await Promise.all([loadTeams(), loadAllRotations()]);
  if (state.teams.length > 0) {
    await selectTeam(state.teams[0].id);
  }
};
