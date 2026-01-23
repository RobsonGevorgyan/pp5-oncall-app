import { state, elements } from "../state.js";
import { toggleCalendarTeam } from "../storage.js";
import { selectTeam } from "../ui.js";

export const renderTeams = () => {
  elements.teamList.innerHTML = "";
  elements.teamToggle.innerHTML = "";
  elements.activeToggle.innerHTML = "";

  if (state.teams.length === 0) {
    elements.teamList.innerHTML = "<div class=\"hint\">No teams yet.</div>";
    elements.teamToggle.innerHTML = "<div class=\"hint\">No teams for calendar.</div>";
    elements.activeToggle.innerHTML = "<div class=\"hint\">No teams to activate.</div>";
    elements.detailName.value = "";
    elements.detailCalendar.value = "";
    elements.detailName.disabled = true;
    elements.detailCalendar.disabled = true;
    elements.deleteTeam.disabled = true;
    elements.activeTeam.textContent = "Active team: none";
    return;
  }

  state.teams.forEach((team) => {
    const item = document.createElement("div");
    item.className = "list-item";
    if (team.id === state.selectedTeamId) {
      item.classList.add("active");
    }
    const calendarLabel = team.calendar_id ? team.calendar_id : "Calendar ID missing";
    item.innerHTML = `
      <strong>${team.name}</strong>
      <div class="rotation-meta">${calendarLabel}</div>
    `;
    item.addEventListener("click", () => selectTeam(team.id));
    elements.teamList.appendChild(item);

    const button = document.createElement("button");
    button.type = "button";
    button.className = `team-chip${state.calendarTeams.includes(team.id) ? " active" : ""}`;
    button.textContent = team.name;
    button.addEventListener("click", () => toggleCalendarTeam(team.id));
    elements.teamToggle.appendChild(button);

    const activeButton = document.createElement("button");
    activeButton.type = "button";
    activeButton.className = `team-chip${team.id === state.selectedTeamId ? " active" : ""}`;
    activeButton.textContent = team.name;
    activeButton.addEventListener("click", () => selectTeam(team.id));
    elements.activeToggle.appendChild(activeButton);
  });

  const selectedTeam = state.teams.find((team) => team.id === state.selectedTeamId);
  if (selectedTeam) {
    elements.detailName.value = selectedTeam.name;
    elements.detailCalendar.value = selectedTeam.calendar_id || "";
    elements.detailName.disabled = false;
    elements.detailCalendar.disabled = false;
    elements.deleteTeam.disabled = false;
    elements.activeTeam.textContent = `Active team: ${selectedTeam.name}`;
  } else {
    elements.detailName.value = "";
    elements.detailCalendar.value = "";
    elements.detailName.disabled = true;
    elements.detailCalendar.disabled = true;
    elements.deleteTeam.disabled = true;
    elements.activeTeam.textContent = "Active team: none";
  }
};
