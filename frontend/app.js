const state = {
  user: null,
  teams: [],
  members: [],
  allRotations: [],
  selectedTeamId: null,
  calendarMonth: new Date(),
  draggedRotationId: null,
  calendarTeams: [],
};

const elements = {
  app: document.getElementById("app"),
  loginCard: document.getElementById("login-card"),
  navRibbon: document.getElementById("nav-ribbon"),
  userName: document.getElementById("user-name"),
  userEmail: document.getElementById("user-email"),
  logoutBtn: document.getElementById("logout-btn"),
  tabHome: document.getElementById("tab-home"),
  tabSettings: document.getElementById("tab-settings"),
  homeView: document.getElementById("home-view"),
  settingsView: document.getElementById("settings-view"),
  teamList: document.getElementById("team-list"),
  memberList: document.getElementById("member-list"),
  teamCount: document.getElementById("team-count"),
  memberCount: document.getElementById("member-count"),
  teamToggle: document.getElementById("team-toggle"),
  activeToggle: document.getElementById("active-toggle"),
  activeTeam: document.getElementById("active-team"),
  teamDetailForm: document.getElementById("team-detail-form"),
  detailName: document.getElementById("detail-name"),
  detailCalendar: document.getElementById("detail-calendar"),
  deleteTeam: document.getElementById("delete-team"),
  calendar: document.getElementById("calendar"),
  calendarTitle: document.getElementById("calendar-title"),
  prevMonth: document.getElementById("prev-month"),
  nextMonth: document.getElementById("next-month"),
  syncCalendar: document.getElementById("sync-calendar"),
  stats: document.getElementById("stats"),
  assignModal: document.getElementById("assign-modal"),
  assignMemberList: document.getElementById("assign-member-list"),
  assignInfo: document.getElementById("assign-info"),
  closeAssign: document.getElementById("close-assign"),
};

const api = async (url, options = {}) => {
  const response = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    credentials: "same-origin",
    ...options,
  });

  if (response.status === 204) {
    return null;
  }

  if (!response.ok) {
    const message = await response.text();
    throw new Error(message || "Request failed");
  }

  return response.json();
};

const calendarStorageKey = "calendar_team_ids";

const readStoredCalendarTeams = () => {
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

const syncCalendarTeams = () => {
  const stored = readStoredCalendarTeams();
  const availableIds = new Set(state.teams.map((team) => team.id));
  let selection = stored ? stored.filter((id) => availableIds.has(id)) : [];
  if (selection.length === 0) {
    selection = state.teams.map((team) => team.id);
  }
  state.calendarTeams = selection;
  localStorage.setItem(calendarStorageKey, JSON.stringify(selection));
};

const toggleCalendarTeam = (teamId) => {
  const index = state.calendarTeams.indexOf(teamId);
  if (index >= 0) {
    state.calendarTeams.splice(index, 1);
  } else {
    state.calendarTeams.push(teamId);
  }
  localStorage.setItem(calendarStorageKey, JSON.stringify(state.calendarTeams));
  renderTeams();
  renderCalendar();
};

const setActiveTab = (tab) => {
  const isHome = tab === "home";
  elements.tabHome.classList.toggle("active", isHome);
  elements.tabSettings.classList.toggle("active", !isHome);
  elements.homeView.classList.toggle("hidden", !isHome);
  elements.settingsView.classList.toggle("hidden", isHome);
};

const setLoggedIn = (user) => {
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

const loadMe = async () => {
  try {
    const user = await api("/api/me");
    setLoggedIn(user);
  } catch (error) {
    setLoggedIn(null);
  }
};

const getTeamShiftTime = (teamId) => {
  const team = state.teams.find((item) => item.id === teamId);
  return team && team.shift_start_time ? team.shift_start_time : "09:00";
};

const getEffectiveDate = (shiftTime) => {
  const now = new Date();
  const [hours, minutes] = shiftTime.split(":").map((value) => Number(value));
  const start = new Date(now);
  start.setHours(hours || 0, minutes || 0, 0, 0);
  const effective = new Date(now);
  if (now < start) {
    effective.setDate(effective.getDate() - 1);
  }
  return toISODate(effective);
};

const loadStats = async () => {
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

const loadTeams = async () => {
  const previousTeamId = state.selectedTeamId;
  state.teams = await api("/api/teams");
  if (!state.teams.find((team) => team.id === state.selectedTeamId)) {
    state.selectedTeamId = state.teams[0] ? state.teams[0].id : null;
  }
  syncCalendarTeams();
  elements.teamCount.textContent = state.teams.length;
  renderTeams();
  if (state.selectedTeamId !== previousTeamId) {
    await loadMembers(state.selectedTeamId);
  }
  await loadStats();
  renderCalendar();
};

const loadMembers = async (teamId) => {
  if (!teamId) {
    state.members = [];
  } else {
    state.members = await api(`/api/teams/${teamId}/members`);
  }
  elements.memberCount.textContent = state.members.length;
  renderMembers();
};

const loadAllRotations = async () => {
  state.allRotations = await api("/api/rotations");
  renderCalendar();
  await loadStats();
};

const renderTeams = () => {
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

const renderMembers = () => {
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
      if (!memberId) {
        return;
      }
      const confirmed = confirm(
        "Remove this member and mark their shifts as unassigned?"
      );
      if (!confirmed) {
        return;
      }
      await deleteMember(memberId);
    });
  });
};

const renderCalendar = () => {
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
        if (!sourceId || sourceId === targetId) {
          return;
        }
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

const deleteMember = async (memberId) => {
  try {
    await api(`/api/teams/${state.selectedTeamId}/members/${memberId}`, {
      method: "DELETE",
    });
    await Promise.all([loadMembers(state.selectedTeamId), loadAllRotations(), loadStats()]);
  } catch (error) {
    alert(error.message);
  }
};

const deleteTeam = async () => {
  if (!state.selectedTeamId) {
    alert("Select a team");
    return;
  }
  const confirmed = confirm("Delete this team and all of its data?");
  if (!confirmed) {
    return;
  }
  try {
    await api(`/api/teams/${state.selectedTeamId}`, { method: "DELETE" });
    await Promise.all([loadTeams(), loadAllRotations(), loadStats()]);
  } catch (error) {
    alert(error.message);
  }
};

const selectTeam = async (teamId) => {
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

const swapRotationMember = async (rotationId, memberId) =>
  api(`/api/rotations/${rotationId}/swap`, {
    method: "POST",
    body: JSON.stringify({ member_id: memberId }),
  });

const swapRotations = async (sourceId, targetId) => {
  const source = state.allRotations.find((rotation) => rotation.id === sourceId);
  const target = state.allRotations.find((rotation) => rotation.id === targetId);

  if (!source || !target) {
    return;
  }

  if (!source.member_id || !target.member_id) {
    alert("To swap, both shifts must have an assigned person.");
    return;
  }

  if (source.team_id !== target.team_id) {
    alert("You can only swap shifts within the same team.");
    return;
  }

  if (source.member_id === target.member_id) {
    return;
  }

  try {
    await swapRotationMember(targetId, source.member_id);
    await swapRotationMember(sourceId, target.member_id);
    await loadAllRotations();
  } catch (error) {
    alert(error.message);
    await loadAllRotations();
  }
};

const findRotationForDate = (dateStr) =>
  state.allRotations.find(
    (rotation) =>
      rotation.team_id === state.selectedTeamId &&
      dateStr >= rotation.starts_on &&
      dateStr <= rotation.ends_on
  );

const assignRotation = async (dateStr, memberId) => {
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

const openAssignModal = (dateStr) => {
  if (!state.selectedTeamId) {
    alert("Select a team to assign a shift.");
    return;
  }
  if (!state.calendarTeams.includes(state.selectedTeamId)) {
    const confirmScope = confirm(
      "The active team is not in the calendar filter. Assign anyway?"
    );
    if (!confirmScope) {
      return;
    }
  }
  const team = state.teams.find((item) => item.id === state.selectedTeamId);
  const teamLabel = team ? `Team: ${team.name}. ` : "";
  const rotation = findRotationForDate(dateStr);
  const current = rotation ? rotation.member_name || "Unassigned" : "No shift";
  elements.assignInfo.textContent = `${teamLabel}Date: ${dateStr}. Current: ${current}.`;
  elements.assignMemberList.innerHTML = "";

  if (state.members.length === 0) {
    elements.assignMemberList.innerHTML = "<div class=\"hint\">No team members.</div>";
  } else {
    state.members.forEach((member) => {
      const item = document.createElement("div");
      item.className = "list-item";
      item.textContent = member.full_name;
      item.addEventListener("click", () => assignRotation(dateStr, member.id));
      elements.assignMemberList.appendChild(item);
    });
  }

  elements.assignModal.classList.remove("hidden");
};

const closeAssignModal = () => {
  elements.assignModal.classList.add("hidden");
};

const toISODate = (date) => {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
};

const bindForms = () => {
  elements.tabHome.addEventListener("click", () => setActiveTab("home"));
  elements.tabSettings.addEventListener("click", () => setActiveTab("settings"));

  document.getElementById("admin-login-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const form = event.target;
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

  document.getElementById("team-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const form = event.target;
    try {
      await api("/api/teams", {
        method: "POST",
        body: JSON.stringify({
          name: form.name.value,
          calendar_id: form.calendar_id.value,
        }),
      });
      form.reset();
      await loadTeams();
    } catch (error) {
      alert(error.message);
    }
  });

  elements.teamDetailForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!state.selectedTeamId) {
      alert("Select a team");
      return;
    }
    const form = event.target;
    try {
      await api(`/api/teams/${state.selectedTeamId}`, {
        method: "PUT",
        body: JSON.stringify({
          name: form.name.value,
          calendar_id: form.calendar_id.value,
        }),
      });
      await loadTeams();
    } catch (error) {
      alert(error.message);
    }
  });

  elements.deleteTeam.addEventListener("click", deleteTeam);

  document.getElementById("member-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!state.selectedTeamId) {
      alert("Select a team");
      return;
    }
    const form = event.target;
    try {
      await api(`/api/teams/${state.selectedTeamId}/members`, {
        method: "POST",
        body: JSON.stringify({
          full_name: form.full_name.value,
          phone: form.phone.value,
        }),
      });
      form.reset();
      await loadMembers(state.selectedTeamId);
    } catch (error) {
      alert(error.message);
    }
  });

  document.getElementById("rotation-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!state.selectedTeamId) {
      alert("Select a team");
      return;
    }
    const form = event.target;
    try {
      await api(`/api/teams/${state.selectedTeamId}/rotations/generate`, {
        method: "POST",
        body: JSON.stringify({
          start_date: form.start_date.value,
          start_time: form.start_time.value,
          weeks: Number(form.weeks.value || 4),
          shift_days: Number(form.shift_days.value || 7),
          replace: form.replace.checked,
        }),
      });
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
      const response = await api(`/api/teams/${state.selectedTeamId}/calendar/sync`, {
        method: "POST",
      });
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
  elements.assignModal.addEventListener("click", (event) => {
    if (event.target === elements.assignModal) {
      closeAssignModal();
    }
  });

};

const bootstrapData = async () => {
  await Promise.all([loadTeams(), loadAllRotations()]);
  if (state.teams.length > 0) {
    await selectTeam(state.teams[0].id);
  }
};

const init = async () => {
  bindForms();
  await loadMe();
  if (state.user) {
    await bootstrapData();
  }
};

document.addEventListener("DOMContentLoaded", init);
