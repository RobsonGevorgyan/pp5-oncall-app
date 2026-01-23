import { state, elements } from "../state.js";
import { getTeamShiftTime, getEffectiveDate } from "../ui.js";

export const renderStats = () => {
  if (state.teams.length === 0) {
    elements.stats.innerHTML = "<div class=\"hint\">No on-call assignments yet.</div>";
    return;
  }

  const summaries = state.teams.map((team) => {
    const shiftTime = getTeamShiftTime(team.id);
    const effectiveDate = getEffectiveDate(shiftTime);
    const rotation = state.allRotations.find(
      (item) =>
        item.team_id === team.id &&
        effectiveDate >= item.starts_on &&
        effectiveDate <= item.ends_on
    );
    const memberName = rotation && rotation.member_name ? rotation.member_name : "Unassigned";
    return `
      <div class="stat-card">
        <h4>${team.name}</h4>
        <span>${memberName}</span>
      </div>
    `;
  });

  elements.stats.innerHTML = summaries.join("");
};
