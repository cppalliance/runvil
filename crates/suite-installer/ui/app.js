(() => {
  const state = {
    mode: "install",
    step: 0,
    ustep: 0,
    os: "windows",
    targetDir: "",
    busy: false,
    uninstallSucceeded: false,
    sizesById: {},
    availableIds: new Set(),
  };

  function post(msg) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify(msg));
    }
  }

  function formatBytes(bytes) {
    if (!bytes || bytes < 1024 * 1024) return "< 1 MB";
    if (bytes >= 1024 * 1024 * 1024) {
      return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
    }
    return `${Math.round(bytes / (1024 * 1024))} MB`;
  }

  const win = document.getElementById("installerWindow");
  const titlebar = document.getElementById("titlebar");
  const screens = [0, 1, 2, 3].map((i) => document.getElementById(`screen-${i}`));
  const uscreens = [0, 1, 2].map((i) => document.getElementById(`uscreen-${i}`));
  const stepItems = Array.from(document.querySelectorAll(".step-item[data-step]"));
  const ustepItems = Array.from(document.querySelectorAll(".step-item[data-ustep]"));
  const stepsList = document.getElementById("stepsList");
  const uninstallStepsList = document.getElementById("uninstallStepsList");
  const titlebarBadge = document.getElementById("titlebarBadge");
  const railKicker = document.getElementById("railKicker");
  const railFootnote = document.getElementById("railFootnote");

  const btnBack = document.getElementById("btnBack");
  const btnSecondary = document.getElementById("btnSecondary");
  const btnPrimary = document.getElementById("btnPrimary");
  const acceptLicense = document.getElementById("acceptLicense");
  const runAuthCheck = document.getElementById("runAuthCheck");

  const compChecks = Array.from(document.querySelectorAll(".comp-check"));
  const agentCheck = compChecks.find((c) => c.dataset.comp === "com.runvil.agent");
  const agentReqTag = document.getElementById("agentReqTag");
  const selectedCountText = document.getElementById("selectedCountText");
  const diskTotal = document.getElementById("diskTotal");

  const installPathValue = document.getElementById("installPathValue");
  const pathFreeValue = document.getElementById("pathFreeValue");
  const readyPathInline = document.getElementById("readyPathInline");
  const uninstallPathInline = document.getElementById("uninstallPathInline");
  const removedPathInline = document.getElementById("removedPathInline");
  const uninstallFreedSize = document.getElementById("uninstallFreedSize");

  const progressFill = document.getElementById("progressFill");
  const installPct = document.getElementById("installPct");
  const installStatusTitle = document.getElementById("installStatusTitle");
  const installStatusSub = document.getElementById("installStatusSub");
  const taskRows = Array.from(document.querySelectorAll(".task-row[data-task]"));
  const logDrawer = document.getElementById("logDrawer");
  const installError = document.getElementById("installError");

  const uninstallProgressFill = document.getElementById("uninstallProgressFill");
  const uninstallPct = document.getElementById("uninstallPct");
  const uninstallStatusTitle = document.getElementById("uninstallStatusTitle");
  const uninstallStatusSub = document.getElementById("uninstallStatusSub");
  const utaskRows = Array.from(document.querySelectorAll(".task-row[data-utask]"));
  const uninstallLogDrawer = document.getElementById("uninstallLogDrawer");
  const uninstallError = document.getElementById("uninstallError");

  const licenseModal = document.getElementById("licenseModal");
  const conflictModal = document.getElementById("conflictModal");
  const conflictTitle = document.getElementById("conflictTitle");
  const conflictBody = document.getElementById("conflictBody");
  const conflictDetail = document.getElementById("conflictDetail");

  function setTargetDir(path, freeBytes) {
    state.targetDir = path;
    installPathValue.textContent = path;
    readyPathInline.textContent = path;
    uninstallPathInline.textContent = path;
    removedPathInline.textContent = path;
    if (typeof freeBytes === "number") {
      pathFreeValue.textContent = `${formatBytes(freeBytes)} free`;
    }
  }

  function selectedComponentIds() {
    return compChecks
      .filter((c) => state.availableIds.has(c.dataset.comp) && c.checked)
      .map((c) => c.dataset.comp);
  }

  function updateComponents() {
    const dependentsChecked = compChecks.some(
      (c) =>
        c.dataset.comp !== "com.runvil.agent" &&
        state.availableIds.has(c.dataset.comp) &&
        c.checked
    );
    if (dependentsChecked) {
      agentCheck.checked = true;
      agentCheck.disabled = true;
      agentReqTag.style.display = "inline-block";
    } else {
      agentCheck.disabled = false;
      agentReqTag.style.display = "none";
    }

    let count = 0;
    let availableCount = 0;
    let totalBytes = 0;
    compChecks.forEach((c) => {
      const id = c.dataset.comp;
      const card = c.closest(".comp-card");
      const present = state.availableIds.has(id);
      card.classList.toggle("hidden", !present);
      if (!present) return;
      availableCount += 1;
      card.classList.toggle("selected", c.checked);
      if (c.checked) {
        count += 1;
        totalBytes += state.sizesById[id] || 0;
      }
    });

    selectedCountText.textContent = `${count} of ${availableCount} components selected`;
    diskTotal.textContent = formatBytes(totalBytes);
    if (state.mode === "install" && state.step === 1) {
      btnPrimary.disabled = count === 0;
    }
  }

  function renderFooter() {
    btnPrimary.classList.remove("btn-danger");
    if (state.mode === "uninstall") {
      if (state.ustep === 0) {
        btnBack.style.visibility = "visible";
        btnBack.textContent = "Cancel";
        btnSecondary.style.display = "none";
        btnPrimary.textContent = "Uninstall Runvil Suite";
        btnPrimary.classList.add("btn-danger");
        btnPrimary.disabled = false;
      } else if (state.ustep === 1) {
        btnBack.style.visibility = "hidden";
        btnSecondary.style.display = "none";
        btnPrimary.textContent = state.busy ? "Removing\u2026" : "Close";
        if (state.busy) btnPrimary.classList.add("btn-danger");
        btnPrimary.disabled = state.busy;
      } else {
        btnBack.style.visibility = "hidden";
        btnSecondary.style.display = "none";
        btnPrimary.textContent = "Close";
        btnPrimary.disabled = false;
      }
      return;
    }

    if (state.step === 0) {
      btnBack.style.visibility = "hidden";
      btnSecondary.style.display = "inline-flex";
      btnSecondary.textContent = "Customize\u2026";
      btnPrimary.textContent = "Install Suite";
      btnPrimary.disabled = !acceptLicense.checked;
    } else if (state.step === 1) {
      btnBack.style.visibility = "visible";
      btnBack.textContent = "Back";
      btnSecondary.style.display = "none";
      btnPrimary.textContent = "Install Runvil Suite";
      updateComponents();
    } else if (state.step === 2) {
      btnBack.style.visibility = state.busy ? "hidden" : "visible";
      btnBack.textContent = "Back";
      btnSecondary.style.display = "none";
      btnPrimary.textContent = state.busy ? "Installing\u2026" : "Close";
      btnPrimary.disabled = state.busy;
    } else {
      btnBack.style.visibility = "hidden";
      btnSecondary.style.display = "none";
      btnPrimary.textContent = "Finish";
      btnPrimary.disabled = false;
    }
  }

  function showInstallStep(step) {
    state.mode = "install";
    state.step = step;
    stepsList.style.display = "flex";
    uninstallStepsList.style.display = "none";
    uscreens.forEach((el) => el.classList.remove("active"));
    screens.forEach((el, idx) => el.classList.toggle("active", idx === step));
    stepItems.forEach((item, idx) => {
      item.classList.toggle("active", idx === step);
      item.classList.toggle("done", idx < step);
      item.querySelector(".step-num").textContent = idx < step ? "\u2713" : String(idx + 1);
    });
    renderFooter();
  }

  function showUninstallStep(step) {
    state.mode = "uninstall";
    state.ustep = step;
    stepsList.style.display = "none";
    uninstallStepsList.style.display = "flex";
    screens.forEach((el) => el.classList.remove("active"));
    uscreens.forEach((el, idx) => el.classList.toggle("active", idx === step));
    ustepItems.forEach((item, idx) => {
      item.classList.toggle("active", idx === step);
      item.classList.toggle("done", idx < step);
      item.querySelector(".step-num").textContent = idx < step ? "\u2713" : String(idx + 1);
    });
    renderFooter();
  }

  function updateTaskRow(rows, index, status) {
    const row = rows[index];
    if (!row) return;
    row.classList.toggle("active", status === "running");
    row.classList.toggle("done", status === "done");
    row.querySelector(".task-dot").textContent = status === "done" ? "\u2713" : "";
    row.querySelector(".task-meta").textContent = status;
  }

  function startInstallFlow() {
    state.busy = true;
    installError.classList.remove("visible");
    logDrawer.textContent = "";
    progressFill.style.width = "0%";
    installPct.textContent = "0%";
    taskRows.forEach((_, idx) => updateTaskRow(taskRows, idx, "pending"));
    showInstallStep(2);
    post({
      cmd: "startInstall",
      targetDir: state.targetDir,
      components: selectedComponentIds(),
    });
  }

  function startUninstallFlow() {
    state.busy = true;
    state.uninstallSucceeded = false;
    uninstallError.classList.remove("visible");
    uninstallLogDrawer.textContent = "";
    uninstallProgressFill.style.width = "0%";
    uninstallPct.textContent = "0%";
    utaskRows.forEach((_, idx) => updateTaskRow(utaskRows, idx, "pending"));
    showUninstallStep(1);
    post({ cmd: "startUninstall", targetDir: state.targetDir });
  }

  window.__runvilEvent = function (ev) {
    if (!ev || !ev.kind) return;
    if (ev.kind === "init") {
      state.os = ev.os || "windows";
      win.dataset.os = state.os;
      railKicker.textContent = ev.title || `Runvil Suite ${ev.version}`;
      document.getElementById("heroVersion").textContent = ev.title || `Runvil Suite ${ev.version}`;
      document.getElementById("heroTarget").textContent = ev.targetLabel || "";

      const isUninstall = ev.mode === "uninstall";
      titlebarBadge.innerHTML = isUninstall
        ? `<span class="dot" style="background:#ef8a90"></span>v${ev.version} &middot; Uninstaller`
        : `<span class="dot"></span>v${ev.version} &middot; Offline Setup`;
      railFootnote.innerHTML = isUninstall
        ? "<strong>Safe removal</strong><br>Removes binaries and services while keeping <code>~/.runvil</code> intact."
        : "<strong>Self-contained bundle</strong><br>Installs locally with zero downloads. Speech models fetch on first dictation.";

      if (ev.os === "macos") {
        document.getElementById("shortcutTaskLabel").textContent = "Register .app bundles";
        document.getElementById("uninstallLauncherLabel").textContent = "Clean ~/.zshrc PATH entry & app bundles";
      } else if (ev.os === "linux") {
        document.getElementById("shortcutTaskLabel").textContent = "Create XDG .desktop launcher entries";
        document.getElementById("uninstallLauncherLabel").textContent = "Clean shell PATH entry & .desktop launchers";
      } else {
        document.getElementById("shortcutTaskLabel").textContent = "Create Start Menu shortcuts";
        document.getElementById("uninstallLauncherLabel").textContent = "Remove user PATH entry & Start Menu shortcuts";
      }

      setTargetDir(ev.targetDir || "", ev.freeBytes);

      state.availableIds.clear();
      (ev.components || []).forEach((c) => {
        state.availableIds.add(c.id);
        state.sizesById[c.id] = c.installedBytes || 0;
        const sizeEl = document.querySelector(`[data-size="${c.id}"]`);
        if (sizeEl) sizeEl.textContent = formatBytes(c.installedBytes || 0);
      });
      const tpWelcome = document.getElementById("welcomeTeachpad");
      if (tpWelcome) {
        tpWelcome.style.display = state.availableIds.has("com.runvil.teachpad") ? "flex" : "none";
      }
      updateComponents();

      if (ev.installedManifest) {
        uninstallFreedSize.textContent = `${formatBytes(ev.installedManifest.installedBytes)} freed`;
      }
      if (isUninstall) showUninstallStep(0);
      else showInstallStep(0);
      setTimeout(() => post({ cmd: "painted" }), 40);
    } else if (ev.kind === "folderSelected") {
      setTargetDir(ev.path, ev.freeBytes);
    } else if (ev.kind === "step") {
      if (state.mode === "install") {
        updateTaskRow(taskRows, ev.index, ev.status);
        installStatusTitle.textContent = ev.title;
        installStatusSub.textContent = ev.detail;
        progressFill.style.width = `${ev.percent}%`;
        installPct.textContent = `${ev.percent}%`;
      } else {
        updateTaskRow(utaskRows, ev.index, ev.status);
        uninstallStatusTitle.textContent = ev.title;
        uninstallStatusSub.textContent = ev.detail;
        uninstallProgressFill.style.width = `${ev.percent}%`;
        uninstallPct.textContent = `${ev.percent}%`;
      }
    } else if (ev.kind === "log") {
      const target = state.mode === "install" ? logDrawer : uninstallLogDrawer;
      target.textContent += (target.textContent ? "\n" : "") + ev.line;
      target.scrollTop = target.scrollHeight;
    } else if (ev.kind === "upgrade-blocked") {
      if (ev.reason === "agent-busy") {
        conflictTitle.textContent = "Runvil Agent Is Busy";
        conflictBody.textContent =
          "Runvil Agent has active work in progress. Wait for active tasks to finish and click Retry, or Abort.";
      } else {
        conflictTitle.textContent = "Close Open Runvil Applications";
        conflictBody.textContent =
          "One or more Runvil applications are still open. Close Runvil Workshop, Runvil Assistant, and TeachPad, then click Retry.";
      }
      conflictDetail.textContent = ev.detail || "Active Runvil process detected.";
      conflictModal.classList.add("open");
    } else if (ev.kind === "installDone") {
      state.busy = false;
      setTargetDir(ev.targetDir);
      showInstallStep(3);
    } else if (ev.kind === "uninstallDone") {
      state.busy = false;
      state.uninstallSucceeded = true;
      setTargetDir(ev.targetDir);
      showUninstallStep(2);
    } else if (ev.kind === "error") {
      state.busy = false;
      const box = state.mode === "install" ? installError : uninstallError;
      box.textContent = ev.message;
      box.classList.add("visible");
      renderFooter();
    }
  };

  // Window drag & controls
  titlebar.addEventListener("mousedown", (e) => {
    if (e.button !== 0 || e.target.closest("button")) return;
    post({ cmd: "dragWindow" });
  });
  ["winMin", "macMin"].forEach((id) => {
    document.getElementById(id).addEventListener("click", () => post({ cmd: "minimize" }));
  });
  ["winClose", "macClose"].forEach((id) => {
    document.getElementById(id).addEventListener("click", () => post({ cmd: "close" }));
  });

  acceptLicense.addEventListener("change", () => {
    if (state.mode === "install" && state.step === 0) {
      btnPrimary.disabled = !acceptLicense.checked;
    }
  });
  compChecks.forEach((c) => c.addEventListener("change", updateComponents));

  btnBack.addEventListener("click", () => {
    if (state.mode === "uninstall") {
      post({ cmd: "close" });
    } else if (state.step === 1) {
      showInstallStep(0);
    } else if (state.step === 2 && !state.busy) {
      showInstallStep(1);
    }
  });

  btnSecondary.addEventListener("click", () => {
    if (state.mode === "install" && state.step === 0 && acceptLicense.checked) {
      showInstallStep(1);
    }
  });

  btnPrimary.addEventListener("click", () => {
    if (state.mode === "uninstall") {
      if (state.ustep === 0) startUninstallFlow();
      else if (state.uninstallSucceeded) {
        post({ cmd: "finishUninstall" });
      } else {
        post({ cmd: "close" });
      }
      return;
    }
    if (state.step === 0 || state.step === 1) {
      startInstallFlow();
    } else if (state.step === 2 && !state.busy) {
      post({ cmd: "close" });
    } else if (state.step === 3) {
      post({
        cmd: "finishInstall",
        launchAuth: Boolean(runAuthCheck.checked),
        targetDir: state.targetDir,
      });
    }
  });

  document.getElementById("btnBrowse").addEventListener("click", () => {
    post({ cmd: "browseFolder", currentDir: state.targetDir });
  });

  document.getElementById("btnToggleLog").addEventListener("click", (e) => {
    const open = logDrawer.classList.toggle("open");
    e.target.textContent = open ? "Hide install log" : "Show install log";
  });

  document.getElementById("btnToggleUninstallLog").addEventListener("click", (e) => {
    const open = uninstallLogDrawer.classList.toggle("open");
    e.target.textContent = open ? "Hide uninstall log" : "Show uninstall log";
  });

  document.getElementById("btnViewLicense").addEventListener("click", () => {
    licenseModal.classList.add("open");
  });
  document.getElementById("btnCloseLicense").addEventListener("click", () => {
    licenseModal.classList.remove("open");
  });
  document.getElementById("btnAcceptCloseLicense").addEventListener("click", () => {
    acceptLicense.checked = true;
    licenseModal.classList.remove("open");
    renderFooter();
  });

  document.getElementById("btnRetryConflict").addEventListener("click", () => {
    conflictModal.classList.remove("open");
    post({ cmd: "upgradeDecision", action: "retry" });
  });
  ["btnAbortConflict", "btnCloseConflict"].forEach((id) => {
    document.getElementById(id).addEventListener("click", () => {
      conflictModal.classList.remove("open");
      post({ cmd: "upgradeDecision", action: "abort" });
    });
  });

  document.getElementById("btnCopyCmd").addEventListener("click", (e) => {
    navigator.clipboard?.writeText("runvil auth").catch(() => {});
    e.target.textContent = "Copied";
    setTimeout(() => {
      e.target.textContent = "Copy";
    }, 1200);
  });

  document.querySelectorAll("[data-external]").forEach((link) => {
    link.addEventListener("click", (e) => {
      e.preventDefault();
      post({ cmd: "openExternal", url: link.dataset.external });
    });
  });

  post({ cmd: "ready" });
})();
