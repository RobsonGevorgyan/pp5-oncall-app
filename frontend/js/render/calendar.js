import { state, elements } from "../state.js";
import { toISODate, openAssignModal, swapRotations, getTeamShiftTime } from "../ui.js";

export const renderCalendar = () => {
  const date = state.calendarMonth;
  const year = date.getFullYear();
  const month = date.getMonth();
  const firstDay = new Date(year, month, 1);
  const lastDay = new Date(year, month + 1, 0);

  const title = firstDay.toLocaleString("en", { month: "long", year: "numeric" });
  elements.calendarTitle.textContent = title;

  const startOffset = (firstDay.getDay() + 6) % 7;
  const totalCells = startOffset + lastDay.getDate();

  elements.calendar.innerHTML = "";

  for (let i = 0; i < startOffset; i += 1) {
    const cell = document.createElement("div");
    cell.className = "calendar-cell";
    elements.calendar.appendChild(cell);
  }

  for (let day = 1; day <= lastDay.getDate(); day += 1) {
    const cell = document.createElement("div");
    cell.className = "calendar-cell";
    const dateStr = toISODate(new Date(year, month, day));
    const allowedTeams = new Set(state.calendarTeams);
    const scopedRotations = state.allRotations.filter((rotation) =>
      allowedTeams.has(rotation.team_id)
    );
    const events = scopedRotations.filter(
      (rotation) => dateStr >= rotation.starts_on && dateStr <= rotation.ends_on
    );

    cell.innerHTML = `<div class="date">${day}</div>`;
    cell.addEventListener("click", () => openAssignModal(dateStr));

    events.slice(0, 3).forEach((event) => {
      const eventEl = document.createElement("div");
      const memberName = event.member_name || "Unassigned";
      const unassigned = !event.member_id;
      const shiftTime = getTeamShiftTime(event.team_id);
      eventEl.className = `event${unassigned ? " unassigned" : ""}`;
      eventEl.draggable = !unassigned;
      eventEl.dataset.rotationId = event.id;
      eventEl.dataset.teamId = event.team_id;
      eventEl.dataset.memberId = event.member_id || "";
      eventEl.innerHTML = `
        <div class="event-title">${event.team_name}: ${memberName}</div>
        <div class="event-time">${shiftTime} - ${shiftTime}</div>
      `;

      if (!unassigned) {
        eventEl.addEventListener("dragstart", (dragEvent) => {
          state.draggedRotationId = event.id;
          dragEvent.dataTransfer.setData("text/plain", event.id);
          dragEvent.dataTransfer.effectAllowed = "move";
          eventEl.classList.add("dragging");
        });

        eventEl.addEventListener("dragend", () => {
          state.draggedRotationId = null;
          eventEl.classList.remove("dragging");
        });
      }

      eventEl.addEventListener("dragover", (dragEvent) => {
        dragEvent.preventDefault();
        dragEvent.dataTransfer.dropEffect = "move";
        eventEl.classList.add("drop-target");
      });

      eventEl.addEventListener("dragleave", () => {
        eventEl.classList.remove("drop-target");
      });

      eventEl.addEventListener("drop", async (dragEvent) => {
        dragEvent.preventDefault();
        eventEl.classList.remove("drop-target");
        const sourceId =
          state.draggedRotationId || dragEvent.dataTransfer.getData("text/plain");
        const targetId = event.id;
        if (!sourceId || sourceId === targetId) return;
        await swapRotations(sourceId, targetId);
      });

      eventEl.addEventListener("click", (clickEvent) => {
        clickEvent.stopPropagation();
        openAssignModal(dateStr);
      });

      cell.appendChild(eventEl);
    });

    if (events.length > 3) {
      const more = document.createElement("div");
      more.className = "event";
      more.textContent = `+${events.length - 3} more`;
      more.addEventListener("click", (clickEvent) => {
        clickEvent.stopPropagation();
        openAssignModal(dateStr);
      });
      cell.appendChild(more);
    }

    elements.calendar.appendChild(cell);
  }

  for (let i = totalCells; i < 42; i += 1) {
    const cell = document.createElement("div");
    cell.className = "calendar-cell";
    elements.calendar.appendChild(cell);
  }
};
