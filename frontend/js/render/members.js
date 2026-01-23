import { state, elements } from "../state.js";
import { deleteMember } from "../ui.js";

export const renderMembers = () => {
  elements.memberList.innerHTML = "";
  if (!state.selectedTeamId) {
    elements.memberList.innerHTML = "<div class=\"hint\">Select a team</div>";
    return;
  }

  state.members.forEach((member) => {
    const item = document.createElement("div");
    item.className = "list-item";
    item.innerHTML = `
      <div class="member-row">
        <div>
          <strong>${member.full_name}</strong>
          <div class="rotation-meta">${member.phone}</div>
        </div>
        <button class="btn btn-delete" data-delete-member="${member.id}">Remove</button>
      </div>
    `;
    elements.memberList.appendChild(item);
  });

  elements.memberList.querySelectorAll("button[data-delete-member]").forEach((button) => {
    button.addEventListener("click", async (event) => {
      event.stopPropagation();
      const memberId = button.dataset.deleteMember;
      if (!memberId) return;

      const confirmed = confirm(
        "Remove this member and mark their shifts as unassigned?"
      );
      if (!confirmed) return;

      await deleteMember(memberId);
    });
  });
};
