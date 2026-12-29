/* ==========================================================================
   BlinkIM Landing Page Interactive Behaviors
   - Atmospheric Mist Hero Canvas & Ecosystem Particle Field
   - Scroll-activated Floating Glass Capsule Header
   - OS Detection for Smart Download Button + Split Dropdown
   - Interactive Hero Window (Channels, Quick Drop, Live TOTP, Local Echo)
   - Live RFC 6238-style 30s TOTP Countdown Ring
   - Storage & Protocol Inspector Tabs + Screenshot Gallery Tabs
   - One-click Copy for Developer CLI Commands
   ========================================================================== */

(() => {
  "use strict";

  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const isZh = document.documentElement.lang.toLowerCase().startsWith("zh");

  /* 1. Smart OS detection for Hero & Floating Download Buttons */
  function detectOS() {
    const ua = navigator.userAgent || "";
    const plat = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    const combined = `${plat} ${ua}`.toLowerCase();
    if (combined.includes("android")) {
      return {
        label: isZh ? "下载 Android APK" : "Download for Android",
        href: "https://github.com/ssshier/blinkim/releases",
      };
    }
    if (combined.includes("win")) {
      return {
        label: isZh ? "下载 Windows 版" : "Download for Windows",
        href: "https://github.com/ssshier/blinkim/releases",
      };
    }
    if (combined.includes("linux") && !combined.includes("android")) {
      return {
        label: isZh ? "下载 Linux 版" : "Download for Linux",
        href: "https://github.com/ssshier/blinkim/releases",
      };
    }
    if (/iphone|ipad|ipod/.test(combined)) {
      return {
        label: isZh ? "构建 iOS 客户端" : "Build for iOS",
        href: "https://github.com/ssshier/blinkim#ios",
      };
    }
    return {
      label: isZh ? "下载 macOS 版" : "Download for macOS",
      href: "https://github.com/ssshier/blinkim/releases",
    };
  }

  const os = detectOS();
  document.querySelectorAll("[data-os-download-label]").forEach((el) => {
    el.textContent = os.label;
  });
  document.querySelectorAll("[data-os-download-link]").forEach((el) => {
    el.setAttribute("href", os.href);
  });

  /* 2. Split Download Dropdown Menus */
  const splitWraps = [...document.querySelectorAll("[data-dropdown]")];
  function closeAllDropdowns() {
    splitWraps.forEach((wrap) => {
      wrap.classList.remove("is-open");
      const btn = wrap.querySelector("[data-dropdown-toggle]");
      if (btn) btn.setAttribute("aria-expanded", "false");
    });
  }

  splitWraps.forEach((wrap) => {
    const toggle = wrap.querySelector("[data-dropdown-toggle]");
    if (!toggle) return;
    toggle.addEventListener("click", (e) => {
      e.stopPropagation();
      const willOpen = !wrap.classList.contains("is-open");
      closeAllDropdowns();
      if (willOpen) {
        wrap.classList.add("is-open");
        toggle.setAttribute("aria-expanded", "true");
      }
    });
  });

  document.addEventListener("click", closeAllDropdowns);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeAllDropdowns();
  });

  /* 3. Scroll-activated Floating Glass Pill Header */
  const floatingNav = document.querySelector("[data-floating-nav]");
  if (floatingNav) {
    const updateNav = () => {
      const show = window.scrollY > 360;
      floatingNav.classList.toggle("is-visible", show);
      floatingNav.setAttribute("aria-hidden", show ? "false" : "true");
      if ("inert" in floatingNav) {
        floatingNav.inert = !show;
      }
    };
    updateNav();
    window.addEventListener("scroll", updateNav, { passive: true });
  }

  /* 4. Scroll Reveal Observer */
  const revealEls = [...document.querySelectorAll(".reveal")];
  if (!reducedMotion && "IntersectionObserver" in window) {
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-revealed");
            io.unobserve(entry.target);
          }
        });
      },
      { threshold: 0.08, rootMargin: "0px 0px -40px 0px" }
    );
    revealEls.forEach((el) => io.observe(el));
  } else {
    revealEls.forEach((el) => el.classList.add("is-revealed"));
  }

  /* 5. Hero Real Screenshot Switcher */
  const heroShotTabs = [...document.querySelectorAll("[data-hero-shot-tab]")];
  const heroShots = [...document.querySelectorAll("[data-hero-shot]")];
  heroShotTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.getAttribute("data-hero-shot-tab");
      heroShotTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", active ? "true" : "false");
      });
      heroShots.forEach((fig) => {
        fig.classList.toggle("is-active", fig.getAttribute("data-hero-shot") === target);
      });
    });
  });

  /* 6. Live Synchronized 30s TOTP Countdown Ring & Deterministic Code Rotation */
  const totpCodes = [...document.querySelectorAll("[data-totp-seed]")];
  const totpSeconds = [...document.querySelectorAll("[data-totp-sec]")];
  const totpCircles = [...document.querySelectorAll("[data-totp-circle]")];
  const CIRC = 2 * Math.PI * 11;

  function pseudoTotp(seed, step) {
    let h = (seed ^ (step * 2654435761)) >>> 0;
    h = Math.imul(h ^ (h >>> 16), 2246822507) >>> 0;
    h = Math.imul(h ^ (h >>> 13), 3266489909) >>> 0;
    h = (h ^ (h >>> 16)) >>> 0;
    const digits = String(h % 1000000).padStart(6, "0");
    return `${digits.slice(0, 3)} ${digits.slice(3)}`;
  }

  function tickTotp() {
    const nowSec = Math.floor(Date.now() / 1000);
    const step = Math.floor(nowSec / 30);
    const rem = 30 - (nowSec % 30);
    totpCodes.forEach((el) => {
      const seed = Number(el.getAttribute("data-totp-seed")) || 1337;
      el.textContent = pseudoTotp(seed, step);
    });
    totpSeconds.forEach((el) => {
      el.textContent = `${rem}s`;
    });
    const offset = CIRC * (1 - rem / 30);
    totpCircles.forEach((circle) => {
      circle.style.strokeDasharray = `${CIRC}`;
      circle.style.strokeDashoffset = `${offset}`;
    });
  }

  if (totpCodes.length > 0) {
    tickTotp();
    setInterval(tickTotp, 1000);
  }

  /* 7. Bento Card 4: Storage & Protocol Inspector Filter Tabs */
  const inspTabs = [...document.querySelectorAll("[data-inspector-tab]")];
  const inspRows = [...document.querySelectorAll("[data-inspector-row]")];
  inspTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const filter = tab.getAttribute("data-inspector-tab");
      inspTabs.forEach((t) => t.classList.toggle("is-active", t === tab));
      inspRows.forEach((row) => {
        const kind = row.getAttribute("data-inspector-row");
        row.style.display = filter === "all" || kind === filter ? "flex" : "none";
      });
    });
  });

  /* 8. Screenshot Gallery Tabs */
  const galTabs = [...document.querySelectorAll("[data-gallery-tab]")];
  const galPanels = [...document.querySelectorAll("[data-gallery-panel]")];
  galTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.getAttribute("data-gallery-tab");
      galTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", active ? "true" : "false");
      });
      galPanels.forEach((panel) => {
        panel.classList.toggle("is-active", panel.getAttribute("data-gallery-panel") === target);
      });
    });
  });

  /* 9. Copy Buttons in Developer Experience Section */
  document.querySelectorAll("[data-copy-text]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const text = btn.getAttribute("data-copy-text") || "";
      try {
        await navigator.clipboard.writeText(text);
      } catch (_) {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      }
      const orig = btn.textContent;
      btn.textContent = isZh ? "已复制" : "Copied";
      btn.classList.add("is-copied");
      setTimeout(() => {
        btn.textContent = orig;
        btn.classList.remove("is-copied");
      }, 1800);
    });
  });

  /* 10. Hero Atmospheric Mist-Ray Canvas (DSH Midnight-Blue Light Beam Aesthetic) */
  const heroCanvas = document.getElementById("hero-canvas");
  if (heroCanvas && heroCanvas.getContext) {
    const ctx = heroCanvas.getContext("2d");
    let width = 0;
    let height = 0;
    let rafId = 0;

    function resizeHero() {
      const rect = heroCanvas.parentElement.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = rect.width;
      height = rect.height;
      heroCanvas.width = Math.floor(width * dpr);
      heroCanvas.height = Math.floor(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }

    function drawHero(t) {
      ctx.clearRect(0, 0, width, height);

      // Base midnight slate mist gradient
      const base = ctx.createLinearGradient(0, 0, width * 0.85, height);
      base.addColorStop(0, "#101b32");
      base.addColorStop(0.35, "#233c69");
      base.addColorStop(0.65, "#192b4e");
      base.addColorStop(1, "#0a0a0a");
      ctx.fillStyle = base;
      ctx.fillRect(0, 0, width, height);

      // Soft diagonal atmospheric light shafts (DSH signature top-right glow + diagonal mist beams)
      const shift = reducedMotion ? 0 : Math.sin(t * 0.00035) * 48;
      const shift2 = reducedMotion ? 0 : Math.cos(t * 0.00028) * 36;

      ctx.save();
      ctx.globalCompositeOperation = "screen";

      // Warm-silver cool mist top-right highlight
      const g1 = ctx.createRadialGradient(
        width * 0.86 + shift,
        height * 0.04,
        20,
        width * 0.82 + shift,
        height * 0.14,
        width * 0.56
      );
      g1.addColorStop(0, "rgba(182, 204, 248, 0.44)");
      g1.addColorStop(0.42, "rgba(95, 131, 206, 0.24)");
      g1.addColorStop(1, "rgba(10, 10, 10, 0)");
      ctx.fillStyle = g1;
      ctx.fillRect(0, 0, width, height);

      // Center-left Mist Blue beam
      const g2 = ctx.createRadialGradient(
        width * 0.28 + shift2,
        height * 0.18,
        10,
        width * 0.34 + shift2,
        height * 0.26,
        width * 0.5
      );
      g2.addColorStop(0, "rgba(92, 134, 214, 0.34)");
      g2.addColorStop(0.5, "rgba(45, 76, 138, 0.18)");
      g2.addColorStop(1, "rgba(10, 10, 10, 0)");
      ctx.fillStyle = g2;
      ctx.fillRect(0, 0, width, height);

      // Diagonal volumetric shaft
      ctx.translate(width * 0.5, height * 0.24);
      ctx.rotate(-0.42);
      const beam = ctx.createLinearGradient(-width * 0.4, 0, width * 0.4, 0);
      beam.addColorStop(0, "rgba(151, 177, 240, 0)");
      beam.addColorStop(0.35, "rgba(128, 162, 232, 0.13)");
      beam.addColorStop(0.5, "rgba(196, 214, 255, 0.16)");
      beam.addColorStop(0.68, "rgba(75, 103, 180, 0.08)");
      beam.addColorStop(1, "rgba(10, 10, 10, 0)");
      ctx.fillStyle = beam;
      ctx.fillRect(-width * 0.6 + shift * 0.6, -height * 0.8, width * 1.2, height * 1.6);
      ctx.restore();

      if (!reducedMotion) {
        rafId = requestAnimationFrame(drawHero);
      }
    }

    resizeHero();
    drawHero(0);
    window.addEventListener("resize", () => {
      resizeHero();
      if (reducedMotion) drawHero(0);
    });

    document.addEventListener("visibilitychange", () => {
      if (document.hidden && rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      } else if (!document.hidden && !reducedMotion && !rafId) {
        rafId = requestAnimationFrame(drawHero);
      }
    });
  }

  /* 11. Ecosystem Particle Constellation Canvas (DSH Footer CTA Backdrop) */
  const ecoCanvas = document.getElementById("ecosystem-canvas");
  if (ecoCanvas && ecoCanvas.getContext) {
    const ctx = ecoCanvas.getContext("2d");
    let width = 0;
    let height = 0;
    let particles = [];

    function initEco() {
      const rect = ecoCanvas.parentElement.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = rect.width;
      height = rect.height;
      ecoCanvas.width = Math.floor(width * dpr);
      ecoCanvas.height = Math.floor(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      particles = Array.from({ length: 64 }, (_, i) => {
        const angle = (i / 64) * Math.PI * 2;
        const spread = 40 + ((i * 73) % 240);
        return {
          x: width * 0.5 + Math.cos(angle) * spread * 1.35,
          y: height * 0.44 + Math.sin(angle) * spread * 0.62,
          r: 0.9 + ((i * 19) % 14) / 10,
          a: 0.16 + ((i * 31) % 55) / 100,
          vx: (((i * 29) % 10) - 5) * 0.025,
          vy: (((i * 43) % 10) - 5) * 0.02,
        };
      });
    }

    function drawEco() {
      ctx.clearRect(0, 0, width, height);

      // Soft mist glow pools like DSH footer CTA
      const glow = ctx.createRadialGradient(width * 0.5, height * 0.5, 10, width * 0.5, height * 0.5, Math.max(width * 0.38, 280));
      glow.addColorStop(0, "rgba(75, 103, 180, 0.18)");
      glow.addColorStop(0.6, "rgba(35, 60, 105, 0.08)");
      glow.addColorStop(1, "rgba(10, 10, 10, 0)");
      ctx.fillStyle = glow;
      ctx.fillRect(0, 0, width, height);

      particles.forEach((p) => {
        if (!reducedMotion) {
          p.x += p.vx;
          p.y += p.vy;
          if (p.x < 0) p.x = width;
          if (p.x > width) p.x = 0;
          if (p.y < 0) p.y = height;
          if (p.y > height) p.y = 0;
        }
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fillStyle = `rgba(182, 204, 248, ${p.a})`;
        ctx.fill();
      });

      if (!reducedMotion) {
        requestAnimationFrame(drawEco);
      }
    }

    initEco();
    drawEco();
    window.addEventListener("resize", () => {
      initEco();
      if (reducedMotion) drawEco();
    });
  }
})();
