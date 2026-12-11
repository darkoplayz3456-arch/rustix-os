# UX Research: what makes Windows and Linux desktops loved (and sticky)

*Written before the Rustix desktop phrases (32–36). Every design choice in the
Rustix home screen cites a line from here. This is the "research on Windows and
Linux" the desktop was built from — including an honest line between tricks we
copy and dark patterns we refuse.*

## 1. The market reality

- Windows holds **~76% of desktop OS market share** (StatCounter, worldwide,
  Nov 2025 – Nov 2026). macOS + macOS-adjacent make up most of the rest; Linux
  desktop is small but growing.
- Analysis of why Windows stays default (WindowsForum, Feb 2026) names three
  forces that are *not* features of the kernel at all: **deep vendor support,
  familiarity, and institutional momentum**. People don't stay because the NT
  kernel is superior; they stay because switching has a cost they can feel.

## 2. What Windows 11 got right (and users noticed)

- **Centered taskbar + Start menu** — the single most visible Windows 11
  change (Microsoft's own learning-center page leads with it; WindowsCentral's
  first look called the new taskbar "a lot more fluid").
- **Motion confirms touch**: the Start menu "pops up from the bottom of the
  display" (CRN review, Oct 2021). Small, fast animations make every click feel
  acknowledged — users read motion as responsiveness.
- **Softer, rounded, calmer visuals** — "cleaner and softer design with
  rounded edges" (WindowsForum hands-on). Calm defaults lower the perceived
  difficulty of a new OS.
- **Start menu customization is user demand**: TaskbarX (a third-party tool
  just to center/animate taskbar icons) has thousands of users — proof that
  people care about *owning* the home screen's layout.

## 3. What Linux desktops offer that Windows users keep asking for

- **KDE Plasma**: keyboard shortcuts, *Activities* (virtual desktops), layouts,
  widgets, panels, and themes — customization as a first-class feature
  (GeeksforGeeks KDE vs GNOME comparison).
- **GNOME**: simplicity and minimalism — "productivity without distractions"
  (dev.to comparison). The other pole of the same lesson: don't clutter the
  default screen.
- Both approaches coexist: Debian users run GNOME (19.84%) far more than KDE
  (9.58%, pointieststick.com) — **the simple default wins the mainstream;
  the customizable one wins the enthusiasts**. Rustix ships simple defaults
  with the customization behind Settings.

## 4. The dark-pattern line (what we will NOT copy)

A Berkeley BJTL paper (2024) and a 46-page study covered by BetaNews (2026)
document ~10 dark patterns Microsoft uses to steer users (Edge prompts,
repeated re-asking, buried settings). Rustix takes the opposite contract:

| Dark pattern (Windows)            | Rustix rule                                        |
| --------------------------------- | -------------------------------------------------- |
| Nagging repeat prompts            | A notification appears once, then only on change    |
| Buried settings                   | Every setting is one Start-menu click away          |
| Steering to "our" apps            | The Store describes; it never hides alternatives    |
| Irreversible-sounding choices     | Every theme/pattern is revertible in one click      |
| Default lock-in                   | `Exit to shell` is always on the Start menu         |

We copy the *legit* growth mechanics: good defaults, familiarity, feedback,
onboarding — never the coercive ones.

## 5. The 7 transferable tricks (and where Rustix implements them)

1. **Boot to a home screen, not a prompt.** Users meet a desktop in under two
   seconds (splash with staged progress → desktop). Windows/Linux distros
   learned this decades ago: a prompt scares, a desktop welcomes.
   → Rustix phrase 32.
2. **Familiar metaphors cost zero learning.** Taskbar at the bottom, Start at
   the left of the centered group, clock at the right, [X] at the top-right of
   every window. Learned behavior transfers. → phrase 32.
3. **Feedback on every action.** Menus slide, windows animate on open/close,
   the taskbar highlights what is open. Nothing feels dead. → phrases 32–33.
4. **One obvious way to find everything.** Start menu with a working search
   filter (Windows made search the primary launcher). → phrase 32.
5. **Onboarding that ends.** A first-run welcome shows the 6 shortcuts that
   matter, once (writes `/var/firstboot`, never nags again — our explicit
   anti-dark-pattern choice). → phrase 35.
6. **Ownership.** Themes (Midnight/Terminal/Amber/Paper), wallpaper patterns,
   persisted in `/etc/theme.rsc` a user can `cat`. → phrase 35.
7. **Freedom as a feature (Linux's gift).** Virtual workspaces, Alt+Tab
   switcher, a help overlay (`F1`) that lists every shortcut, and a shell that
   can do everything the GUI can. → phrase 36.

## 6. Sources consulted

- StatCounter, "Desktop Operating System Market Share Worldwide":
  https://gs.statcounter.com/os-market-share/desktop/worldwide
- WindowsForum, "Why Windows Remains the Desktop Default: Compatibility &
  Momentum": https://windowsforum.com/news/why-windows-remains-the-desktop-default-compatibility-familiarity-and-institutional-momentum.401386
- Microsoft, "What's New in Windows 11?":
  https://www.microsoft.com/en-us/windows/learning-center/whats-new-in-windows-11
- WindowsCentral, "This is the new centered Start menu and Taskbar UI":
  https://www.windowscentral.com/windows-11-new-start-and-taskbar
- CRN, "Windows 11 Brings Refreshing Design...":
  https://www.crn.com/news/applications-os/review-windows-11-brings-refreshing-design-improved-productivity-and-some-questionable-changes
- BetaNews, "Study says Windows uses 10 dark patterns to favor Edge":
  https://betanews.com/article/windows-dark-patterns-edge-browser-choice-study
- Berkeley BJTL, "Exposing Dark Patterns":
  https://btlj.org/2024/04/exposing-dark-patterns-are-they-harboring-anticompetitive-practices
- GeeksforGeeks, "KDE vs GNOME — Which is Better Desktop Environment":
  https://www.geeksforgeeks.org/blogs/kde-vs-gnome
- pointieststick.com, "Highlights from 2025" (Debian desktop usage):
  https://pointieststick.com/2025/12/28/highlights-from-2025
