import { state, elements } from "./state.js";
import { api } from "./api.js";
import {
  loadTeams,
  loadMembers,
  loadAllRotations,
  bootstrapData,
} from "./data.js";
import { renderTeams } from "./render/teams.js";
import { renderMembers } from "./render/members.js";
import { renderCalendar } from "./render/calendar.js";
import { renderStats } from "./render/stats.js";

export const setActiveTab = (tab) => {
  const isHome = tab === "home";
  elements.tabHome.classList.toggle("active", isHome);
  elements.tabSettings.classList.toggle("active", !isHome);
  elements.homeView.classList.toggle("hidden", !isHome);
  elements.settingsView.classList.toggle("hidden", isHome);
};

export const setLoggedIn = (user) => {
  state.user = user;
  if (user) {
    elements.loginCard.classList.add("hidden");
    elements.navRibbon.classList.remove("hidden");
    elements.app.classList.remove("hidden");
    elements.userName.textContent = user.name;
    elements.userEmail.textContent = user.email;
    setActiveTab("home");
  } else {
    elements.loginCard.classList.remove("hidden");
    elements.navRibbon.classList.add("hidden");
    elements.app.classList.add("hidden");
  }
};

export const getTeamShiftTime = (teamId) => {
  const team = state.teams.find((t) => t.id === teamId);
  return team && team.shift_start_time ? team.shift_start_time : "09:00";
};

export const getEffectiveDate = (shiftTime) => {
  const now = new Date();
  const [h, m] = shiftTime.split(":").map(Number);
  const start = new Date(now);
  start.setHours(h || 0, m || 0, 0, 0);
  const effective = new Date(now);
  if (now < start) effective.setDate(effective.getDate() - 1);
  return toISODate(effective);
};

export const selectTeam = async (teamId) => {
  if (!teamId) {
    state.selectedTeamId = null;
    renderTeams();
    renderMembers();
    renderCalendar();
    return;
  }
  state.selectedTeamId = teamId;
  await loadMembers(teamId);
  renderTeams();
  renderCalendar();
};

export const deleteMember = async (memberId) => {
  try {
    await api(`/api/teams/${state.selectedTeamId}/members/${memberId}`, {
      method: "DELETE",
    });
    await Promise.all([
      loadMembers(state.selectedTeamId),
      loadAllRotations(),
    ]);
    renderStats();
  } catch (error) {
    alert(error.message);
  }
};

export const swapRotationMember = (rotationId, memberId) =>
  api(`/api/rotations/${rotationId}/swap`, {
    method: "POST",
    body: JSON.stringify({ member_id: memberId }),
  });

export const swapRotations = async (sourceId, targetId) => {
  const source = state.allRotations.find((r) => r.id === sourceId);
  const target = state.allRotations.find((r) => r.id === targetId);
  if (!source || !target) return;

  if (!source.member_id || !target.member_id) {
    alert("To swap, both shifts must have an assigned person.");
    return;
  }

  if (source.team_id !== target.team_id) {
    alert("You can only swap shifts within the same team.");
    return;
  }

  if (source.member_id === target.member_id) return;

  try {
    await swapRotationMember(targetId, source.member_id);
    await swapRotationMember(sourceId, target.member_id);
  } catch (error) {
    alert(error.message);
  } finally {
    await loadAllRotations();
  }
};

export const findRotationForDate = (dateStr) =>
  state.allRotations.find(
    (r) =>
      r.team_id === state.selectedTeamId &&
      dateStr >= r.starts_on &&
      dateStr <= r.ends_on
  );

export const assignRotation = async (dateStr, memberId) => {
  try {
    await api(`/api/teams/${state.selectedTeamId}/rotations/assign`, {
      method: "POST",
      body: JSON.stringify({ date: dateStr, member_id: memberId }),
    });
    await loadAllRotations();
    closeAssignModal();
  } catch (error) {
    alert(error.message);
  }
};

export const openAssignModal = (dateStr) => {
  if (!state.selectedTeamId) {
    alert("Select a team to assign a shift.");
    return;
  }

  const team = state.teams.find((t) => t.id === state.selectedTeamId);
  const teamLabel = team ? `Team: ${team.name}. ` : "";
  const rotation = findRotationForDate(dateStr);
  const current = rotation ? rotation.member_name || "Unassigned" : "No shift";

  elements.assignInfo.textContent = `${teamLabel}Date: ${dateStr}. Current: ${current}.`;
  elements.assignMemberList.innerHTML = "";

  if (state.members.length === 0) {
    elements.assignMemberList.innerHTML =
      '<div class="hint">No team members.</div>';
  } else {
    state.members.forEach((m) => {
      const item = document.createElement("div");
      item.className = "list-item";
      item.textContent = m.full_name;
      item.addEventListener("click", () =>
        assignRotation(dateStr, m.id)
      );
      elements.assignMemberList.appendChild(item);
    });
  }

  elements.assignModal.classList.remove("hidden");
};

export const closeAssignModal = () => {
  elements.assignModal.classList.add("hidden");
};

export const toISODate = (date) => {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
};

export const bindForms = () => {
  elements.tabHome.addEventListener("click", () =>
    setActiveTab("home")
  );
  elements.tabSettings.addEventListener("click", () =>
    setActiveTab("settings")
  );

  document
    .getElementById("admin-login-form")
    .addEventListener("submit", async (e) => {
      e.preventDefault();
      const form = e.target;
      try {
        const user = await api("/auth/admin/login", {
          method: "POST",
          body: JSON.stringify({
            email: form.email.value,
            password: form.password.value,
          }),
        });
        setLoggedIn(user);
        await bootstrapData();
        form.reset();
      } catch (error) {
        alert(error.message);
      }
    });

  elements.logoutBtn.addEventListener("click", async () => {
    await api("/auth/logout", { method: "POST" });
    setLoggedIn(null);
  });

  document
    .getElementById("team-form")
    .addEventListener("submit", async (e) => {
      e.preventDefault();
      const f = e.target;
      try {
        await api("/api/teams", {
          method: "POST",
          body: JSON.stringify({
            name: f.name.value,
            calendar_id: f.calendar_id.value,
          }),
        });
        f.reset();
        await loadTeams();
      } catch (error) {
        alert(error.message);
      }
    });

  elements.teamDetailForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!state.selectedTeamId) return;

    try {
      await api(`/api/teams/${state.selectedTeamId}`, {
        method: "PUT",
        body: JSON.stringify({
          name: e.target.name.value,
          calendar_id: e.target.calendar_id.value,
        }),
      });
      await loadTeams();
    } catch (error) {
      alert(error.message);
    }
  });

  elements.deleteTeam.addEventListener("click", async () => {
    if (!state.selectedTeamId) {
      alert("Select a team");
      return;
    }
    if (!confirm("Delete this team and all of its data?")) return;

    try {
      await api(`/api/teams/${state.selectedTeamId}`, {
        method: "DELETE",
      });
      await Promise.all([loadTeams(), loadAllRotations()]);
    } catch (error) {
      alert(error.message);
    }
  });

  document
    .getElementById("member-form")
    .addEventListener("submit", async (e) => {
      e.preventDefault();
      if (!state.selectedTeamId) {
        alert("Select a team");
        return;
      }

      const f = e.target;
      try {
        await api(
          `/api/teams/${state.selectedTeamId}/members`,
          {
            method: "POST",
            body: JSON.stringify({
              full_name: f.full_name.value,
              phone: f.phone.value,
            }),
          }
        );
        f.reset();
        await loadMembers(state.selectedTeamId);
      } catch (error) {
        alert(error.message);
      }
    });

  document
    .getElementById("rotation-form")
    .addEventListener("submit", async (event) => {
      event.preventDefault();

      if (!state.selectedTeamId) {
        alert("Select a team");
        return;
      }

      const form = event.target;

      try {
        await api(
          `/api/teams/${state.selectedTeamId}/rotations/generate`,
          {
            method: "POST",
            body: JSON.stringify({
              start_date: form.start_date.value,
              start_time: form.start_time.value,
              weeks: Number(form.weeks.value || 4),
              shift_days: Number(form.shift_days.value || 7),
              replace: form.replace.checked,
            }),
          }
        );

        await loadTeams();
        await loadAllRotations();
      } catch (error) {
        alert(error.message);
      }
    });

  elements.syncCalendar.addEventListener("click", async () => {
    if (!state.selectedTeamId) {
      alert("Select a team");
      return;
    }

    try {
      const response = await api(
        `/api/teams/${state.selectedTeamId}/calendar/sync`,
        { method: "POST" }
      );
      alert(`Synced ${response.synced} events.`);
      await loadAllRotations();
    } catch (error) {
      alert(error.message);
    }
  });

  elements.prevMonth.addEventListener("click", () => {
    state.calendarMonth = new Date(
      state.calendarMonth.getFullYear(),
      state.calendarMonth.getMonth() - 1,
      1
    );
    renderCalendar();
  });

  elements.nextMonth.addEventListener("click", () => {
    state.calendarMonth = new Date(
      state.calendarMonth.getFullYear(),
      state.calendarMonth.getMonth() + 1,
      1
    );
    renderCalendar();
  });

  elements.closeAssign.addEventListener("click", closeAssignModal);
  elements.assignModal.addEventListener("click", (e) => {
    if (e.target === elements.assignModal) closeAssignModal();
  });
};
