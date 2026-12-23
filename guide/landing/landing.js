(function () {
  "use strict";

  document.addEventListener("click", function (e) {
    var itab = e.target.closest(".itab");
    if (itab) {
      var box = itab.closest(".install-box");
      if (!box) return;
      box.querySelectorAll(".itab").forEach(function (t) {
        t.classList.toggle("active", t === itab);
      });
      var cmd = box.querySelector(".cmd-text");
      if (cmd) {
        cmd.textContent =
          itab.dataset.os === "win" ? cmd.dataset.win : cmd.dataset.unix;
      }
      return;
    }

    var ctab = e.target.closest(".ctab");
    if (ctab) {
      var explorer = ctab.closest(".explorer");
      if (!explorer) return;
      explorer.querySelectorAll(".ctab").forEach(function (t) {
        t.classList.toggle("active", t === ctab);
      });
      explorer.querySelectorAll(".epane").forEach(function (p) {
        p.classList.toggle("active", p.dataset.pane === ctab.dataset.pane);
      });
      return;
    }

    var copyBtn = e.target.closest(".copy-btn");
    if (copyBtn) {
      var row = copyBtn.closest(".cmd-row");
      var text = row && row.querySelector(".cmd-text");
      if (text && navigator.clipboard) {
        navigator.clipboard.writeText(text.textContent).catch(function () {});
      }
      var prev = copyBtn.textContent;
      copyBtn.textContent = "Copied";
      setTimeout(function () {
        copyBtn.textContent = prev;
      }, 1300);
    }
  });
})();
