import { state } from "./state.js";

export const calendarStorageKey = "calendar_team_ids";

export const readStoredCalendarTeams = () => {
  const raw = localStorage.getItem(calendarStorageKey);
  if (!raw) {
    return null;
  }
  try {
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : null;
  } catch (error) {
    return null;
  }
};

export const syncCalendarTeams = () => {
  const stored = readStoredCalendarTeams();
  const availableIds = new Set(state.teams.map((team) => team.id));
  let selection = stored ? stored.filter((id) => availableIds.has(id)) : [];
  if (selection.length === 0) {
    selection = state.teams.map((team) => team.id);
  }
  state.calendarTeams = selection;
  localStorage.setItem(calendarStorageKey, JSON.stringify(selection));
};

export const toggleCalendarTeam = (teamId) => {
  const index = state.calendarTeams.indexOf(teamId);
  if (index >= 0) {
    state.calendarTeams.splice(index, 1);
  } else {
    state.calendarTeams.push(teamId);
  }
  localStorage.setItem(calendarStorageKey, JSON.stringify(state.calendarTeams));
};
