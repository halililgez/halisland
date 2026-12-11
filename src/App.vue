<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useGlass } from "./composables/useGlass";
import { useSettings } from "./composables/useSettings";
import Tile from "./components/Tile.vue";
import MusicTile from "./components/MusicTile.vue";
import ClaudeTile from "./components/ClaudeTile.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import SystemPanel from "./components/SystemPanel.vue";
import PowerPanel from "./components/PowerPanel.vue";
import ClipboardPanel from "./components/ClipboardPanel.vue";
import TodayPanel from "./components/TodayPanel.vue";
import ControlsPanel from "./components/ControlsPanel.vue";
import SpeedPanel from "./components/SpeedPanel.vue";
import AssistantPanel from "./components/AssistantPanel.vue";
import { useSpeedTest } from "./composables/useSpeedTest";
import { useAssistant } from "./composables/useAssistant";
import { createClientTools } from "./composables/assistantTools";
import { useReminders, countdown } from "./composables/useReminders";
import { useTodos } from "./composables/useTodos";
import { useClipboard } from "./composables/useClipboard";
import { useSystemStats } from "./composables/useSystemStats";
import { useClock } from "./composables/useClock";
import { useFocusTimer } from "./composables/useFocusTimer";
import { useClaudeStatus, type ClaudeState } from "./composables/useClaudeStatus";
import { compactSize, expandedSize, isVertical, useIsland } from "./composables/useIsland";
import { useMedia } from "./composables/useMedia";

const settings = useSettings();
const { now, time, date } = useClock();
const focus = useFocusTimer(computed(() => settings.value.focusMinutes));
const claude = useClaudeStatus();
const islandEl = ref<HTMLElement | null>(null);
const edge = computed(() => settings.value.edge);
const vertical = computed(() => isVertical(edge.value));
const island = useIsland(edge, () => claude.markSeen());
const media = useMedia();

useGlass(
  islandEl,
  computed(() => settings.value.glass),
);

/** Kapak rengi; ayarlardan kapatılabilir. */
const accent = computed(() => (settings.value.tint ? media.accent.value : undefined));

const CLAUDE_COLORS: Record<ClaudeState, string | undefined> = {
  idle: undefined,
  working: "var(--c-working)",
  waiting: "var(--c-waiting)",
  done: "var(--c-done)",
  seen: "var(--c-seen)",
};
const claudeColor = computed(() => CLAUDE_COLORS[claude.state.value]);

const focusActive = computed(() => focus.state.value !== "idle");
const focusColor = computed(() =>
  focus.state.value === "running" || focus.state.value === "finished"
    ? "var(--c-focus)"
    : undefined,
);

/** Açık adanın sekmeleri. Ayarlar sekme değil, dişliyle açılan ayrı sayfa. */

type Tab = "main" | "assistant" | "today" | "controls" | "speed" | "clipboard" | "system" | "power";
const IS_WINDOWS = navigator.userAgent.includes("Windows");

// Tam ekran uygulama açılınca ada gizlenir (fullscreen.rs); geri geldiğinde
// açık panel kalmasın.
listen("fullscreen-hidden", () => island.collapse());

/**
 * Asistan şimdilik yalnızca Windows'ta (backend orada başlatılıyor) ve
 * features.json'da "assistant": true ise derlemeye girer.
 */
const HAS_ASSISTANT = __ASSISTANT__ && IS_WINDOWS;
/**
 * Asistan isteğe bağlı (Faz 23): ayarlarda açılmadıkça sekmesi görünmez,
 * backend de başlatılmaz. Her bilgisayar yerel modeli kaldıramaz.
 */
const assistantOn = computed(() => HAS_ASSISTANT && settings.value.assistant);
const assistantProvider = computed(() => settings.value.assistantProvider);
/** Hatırlatıcılar ve yapılacaklar (asistan da kullanır; tek durum). */
const reminders = useReminders();
const { todos } = useTodos();
const openTodos = computed(() => todos.value.filter((t) => !t.done).length);
/** Kompakt adada geri sayım: en yakın hatırlatıcı bir saatten azsa. */
const reminderLabel = computed(() => {
  const r = reminders.next.value;
  const left = r ? r.at - reminders.now.value : Infinity;
  return left < 3600_000 ? countdown(left) : "";
});
const alarm = computed(() => reminders.fired.value[0] ?? null);

const TABS = computed<{ id: Tab; label: string; badge?: number }[]>(() => [
  { id: "main", label: "Ana" },
  ...(assistantOn.value ? [{ id: "assistant" as const, label: "Asistan" }] : []),
  { id: "today", label: "Bugün", badge: openTodos.value || undefined },
  { id: "controls", label: "Kontrol" },
  { id: "speed", label: "Hız" },
  { id: "clipboard", label: "Pano" },
  { id: "system", label: "Sistem" },
  { id: "power", label: "Güç" },
]);
const tab = ref<Tab>("main");
const settingsOpen = ref(false);
/** Kayan şeritteki sıra: sekmeler, en sağda ayarlar. */
const pageIndex = computed(() =>
  settingsOpen.value ? TABS.value.length : TABS.value.findIndex((t) => t.id === tab.value),
);
const isActive = (t: Tab) => !settingsOpen.value && tab.value === t;

// Ada kapanınca bir dahaki açılışta ana sekmeyle başlasın.
watch(island.expanded, (open) => {
  if (!open) {
    settingsOpen.value = false;
    tab.value = "main";
  }
});

/** Sistem ölçümleri yalnızca sekme görünürken yapılır. */
const systemStats = useSystemStats(
  computed(() => island.expanded.value && isActive("system")),
);

/** Hız testi burada tutulur: ada kapanınca (sayfalar kaldırılınca) yarıda kalmasın. */
const speed = useSpeedTest();
/** Kompakt adada test sürerken canlı değer. */
const speedLabel = computed(() => {
  const p = speed.phase.value;
  const v = speed.live.value;
  if (p === "latency") return `${Math.round(v)} ms`;
  return `${p === "upload" ? "↑" : "↓"}${v >= 100 ? Math.round(v) : v.toFixed(1)}`;
});

/** Asistan burada tutulur: ada kapanınca sohbet ve süren cevap kaybolmasın. */
const assistantActive = computed(() => island.expanded.value && isActive("assistant"));
const assistant = useAssistant(
  assistantActive,
  assistantOn,
  assistantProvider,
  createClientTools({ settings, focus, claude }),
);
// Asistan kapatılınca sekmesi kaybolur; üstündeysek ana sekmeye dön.
watch(assistantOn, (on) => {
  if (!on && tab.value === "assistant") tab.value = "main";
});
// Sohbet 200 px'e sığmıyor: Asistan sekmesinde ada aşağı (altta yukarı) uzar.
watch(
  () => isActive("assistant"),
  (on) => (island.wantTall.value = on),
);

/** Pano geçmişi; liste yalnızca sekme görünürken yenilenir. */
const clip = useClipboard(computed(() => island.expanded.value && isActive("clipboard")));

/** Sağ tık: ayarları adanın içinde açar. Dişli: ayarlar ↔ sekmeler. */
async function openSettings() {
  await island.expand();
  settingsOpen.value = true;
}

function toggleSettings() {
  settingsOpen.value = !settingsOpen.value;
}

function settingsAction(id: string) {
  invoke("settings_action", { id }).catch((e) => console.error("settings_action", e));
}

/** Konum kilitliyken sürükleme alanları kaldırılır, ada yerinden oynamaz. */
const drag = computed(() =>
  settings.value.locked ? {} : { "data-tauri-drag-region": "" },
);

const islandStyle = computed(() => {
  const size = island.expanded.value
    ? expandedSize(edge.value, island.tall.value)
    : compactSize(edge.value);
  return {
    width: `${size.width}px`,
    height: `${size.height}px`,
    "--accent": accent.value ?? "transparent",
  };
});
</script>

<template>
  <div
    ref="islandEl"
    class="island"
    :class="[
      `edge-${edge}`,
      { expanded: island.expanded.value, tinted: !!accent, locked: settings.locked, vertical },
    ]"
    :style="islandStyle"
    @mouseenter="island.hoverIn"
    @mouseleave="island.hoverOut"
    @contextmenu.prevent="openSettings"
  >
    <!-- Kompakt görünüm -->
    <div v-if="!island.expanded.value" class="compact" v-bind="drag">
      <span class="left">
        <span
          class="dot"
          :class="{ on: !!claudeColor }"
          :style="claudeColor ? { background: claudeColor, color: claudeColor } : undefined"
        />
        <img v-if="media.state.value.active && media.artwork.value" class="mini-cover" :src="media.artwork.value" alt="" />
      </span>
      <span v-if="vertical" class="compact-time mono stacked" v-bind="drag">
        <span v-bind="drag">{{ time.split(":")[0] }}</span>
        <span v-bind="drag">{{ time.split(":")[1] }}</span>
      </span>
      <span v-else class="compact-time mono" v-bind="drag">{{ time }}</span>
      <button
        v-if="alarm"
        class="compact-focus compact-alarm"
        :title="`${alarm.text} (kapatmak için tıkla)`"
        @click.stop="reminders.dismiss(alarm.id)"
      >
        <span class="bell" aria-hidden="true">⏰</span>{{ alarm.text }}
      </button>
      <span v-else-if="speed.running.value" class="compact-focus compact-speed mono">{{ speedLabel }}</span>
      <span v-else-if="assistant.busy.value" class="compact-focus compact-assistant" title="Asistan yazıyor">
        <i /><i /><i />
      </span>
      <span v-else-if="focusActive" class="compact-focus mono">{{ focus.label.value }}</span>
      <span v-else-if="reminderLabel" class="compact-focus compact-reminder mono" :title="reminders.next.value?.text">
        <span class="bell-static" aria-hidden="true">⏰</span>{{ reminderLabel }}
      </span>
      <span v-else-if="media.state.value.playing" class="eq" aria-hidden="true">
        <i /><i /><i /><i />
      </span>
      <span v-else class="compact-spacer" />
    </div>

    <!-- Genişletilmiş görünüm -->
    <div v-else class="expanded-view">
      <div v-if="alarm" class="alarm-banner" role="alert">
        <span class="bell" aria-hidden="true">⏰</span>
        <b>{{ alarm.text }}</b>
        <span v-if="reminders.fired.value.length > 1" class="dim">+{{ reminders.fired.value.length - 1 }}</span>
        <button class="chip" @click="reminders.dismiss(alarm.id)">Tamam</button>
      </div>
      <header class="header" v-bind="drag">
        <button v-if="settingsOpen" class="back" @click="settingsOpen = false">
          <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true">
            <path
              d="M15 5l-7 7 7 7"
              fill="none"
              stroke="currentColor"
              stroke-width="2.4"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
          Ayarlar
        </button>
        <span v-else class="mono header-left" v-bind="drag">{{ date }}</span>
        <span v-if="settingsOpen" class="brand" v-bind="drag">Halisland</span>
        <nav
          v-else
          class="tabs"
          role="tablist"
          :style="{ '--tab-index': pageIndex, '--tab-count': TABS.length }"
        >
          <span class="tab-pill" aria-hidden="true" />
          <button
            v-for="t in TABS"
            :key="t.id"
            role="tab"
            :aria-selected="tab === t.id"
            :class="{ active: tab === t.id }"
            @click="tab = t.id"
          >
            {{ t.label }}<sup v-if="t.badge" class="tab-badge">{{ t.badge }}</sup>
          </button>
        </nav>
        <span class="header-right" v-bind="drag">
          <template v-if="settingsOpen">
            <button class="chip" @click="settingsAction('reset-position')">Konumu sıfırla</button>
            <button class="chip danger" @click="settingsAction('quit')">Çıkış</button>
          </template>
          <span v-else class="mono" v-bind="drag">{{ time }}</span>
          <!-- Konum kilidi: hızlı erişim için dişlinin hemen yanında. -->
          <button
            class="icon-btn"
            :class="{ active: settings.locked }"
            :title="settings.locked ? 'Konum kilitli; sürüklemek için kilidi aç' : 'Konumu kilitle'"
            :aria-label="settings.locked ? 'Konum kilidini aç' : 'Konumu kilitle'"
            :aria-pressed="settings.locked"
            @click="settingsAction('lock')"
          >
            <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true">
              <rect x="5" y="11" width="14" height="10" rx="2.5" fill="currentColor" />
              <path
                :d="settings.locked ? 'M8 11V8a4 4 0 0 1 8 0v3' : 'M8 11V8a4 4 0 0 1 7.6-1.7'"
                fill="none"
                stroke="currentColor"
                stroke-width="2.2"
                stroke-linecap="round"
              />
            </svg>
          </button>
          <button
            class="gear icon-btn"
            :class="{ active: settingsOpen }"
            title="Ayarlar"
            aria-label="Ayarlar"
            @click="toggleSettings"
          >
            <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true">
              <path
                fill="currentColor"
                d="M19.4 13a7.6 7.6 0 0 0 0-2l2.1-1.6-2-3.5-2.5 1a7.4 7.4 0 0 0-1.7-1L15 3.3h-4l-.4 2.6a7.4 7.4 0 0 0-1.7 1l-2.5-1-2 3.5L6.6 11a7.6 7.6 0 0 0 0 2l-2.1 1.6 2 3.5 2.5-1a7.4 7.4 0 0 0 1.7 1l.4 2.6h4l.4-2.6a7.4 7.4 0 0 0 1.7-1l2.5 1 2-3.5zM13 15.5a3.5 3.5 0 1 1 0-7 3.5 3.5 0 0 1 0 7z"
                transform="translate(-1 0)"
              />
            </svg>
          </button>
        </span>
      </header>

      <!-- Kayan sayfalar: Ana · Sistem · Güç · (Ayarlar) -->
      <div class="pages">
      <div class="track" :style="{ '--page-index': pageIndex }">
      <div class="tiles page" :inert="!isActive('main')">
        <Tile
          class="music-tile"
          title="Müzik"
          :glow="media.state.value.playing ? accent : undefined"
          :dim="!media.state.value.active"
        >
          <MusicTile
            :state="media.state.value"
            :artwork="media.artwork.value"
            :source="media.source.value"
            :position="media.position.value"
            :progress="media.progress.value"
            @control="media.control"
          />
        </Tile>

        <Tile title="Odak" :glow="focusColor" :pulse="focus.state.value === 'finished'">
          <button class="big mono" @click="focus.toggle()">{{ focus.label.value }}</button>
          <div class="row">
            <button class="chip" @click="focus.toggle()">
              {{ focus.state.value === "running" ? "Duraklat" : "Başlat" }}
            </button>
            <button v-if="focusActive" class="chip" @click="focus.reset()">Sıfırla</button>
          </div>
          <div class="bar"><div class="fill" :style="{ width: `${focus.progress.value * 100}%` }" /></div>
        </Tile>

        <Tile
          class="claude-tile"
          title="Claude"
          :glow="claudeColor"
          :pulse="claude.state.value === 'working' || claude.state.value === 'waiting'"
        >
          <ClaudeTile
            :state="claude.state.value"
            :info="claude.info.value"
            :label="claude.label.value"
            :detail="claude.detail.value"
            :elapsed="claude.elapsed.value"
            :connected="claude.connected.value"
            @focus="claude.focusTerminal"
          />
        </Tile>
      </div>

      <AssistantPanel
        v-if="assistantOn"
        class="page"
        :inert="!isActive('assistant')"
        :active="assistantActive"
        :assistant="assistant"
      />

      <TodayPanel
        class="page"
        :inert="!isActive('today')"
        :active="island.expanded.value && isActive('today')"
        :now="now"
        :city="settings.weatherCity"
        :focus-minutes="settings.focusMinutes"
        :focus="{ state: focus.state.value, label: focus.label.value, progress: focus.progress.value }"
        @focus-toggle="focus.toggle()"
        @focus-reset="focus.reset()"
      />

      <ControlsPanel
        class="page"
        :inert="!isActive('controls')"
        :active="island.expanded.value && isActive('controls')"
      />

      <SpeedPanel class="page" :inert="!isActive('speed')" :speed="speed" :now="now" />

      <ClipboardPanel
        class="page"
        :inert="!isActive('clipboard')"
        :items="clip.items.value"
        :enabled="settings.clipboard"
        @copy="clip.copy"
        @remove="clip.remove"
        @pin="clip.pin"
        @clear="clip.clear"
      />

      <SystemPanel class="page" :inert="!isActive('system')" :stats="systemStats" />

      <PowerPanel
        class="page"
        :inert="!isActive('power')"
        :active="island.expanded.value && isActive('power')"
      />

      <SettingsPanel
        class="page"
        :inert="!settingsOpen"
        :settings="settings"
        :claude-connected="claude.connected.value"
        :has-assistant="HAS_ASSISTANT"
        :is-windows="IS_WINDOWS"
      />
      </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.island {
  position: absolute;
  box-sizing: border-box;
  overflow: hidden;
  border-radius: 22px;
  background: var(--island-bg);
  border: 1px solid var(--island-border);
  transition:
    width 0.38s var(--ease),
    height 0.38s var(--ease),
    border-radius 0.38s var(--ease);
}

/* Ada penceresinde seçili kenara yaslanır ve o kenarın ortasında durur;
   böylece hep ekranın içine doğru açılır. Cam bölgesi de aynı yeri
   kullanır (src-tauri/src/island.rs → Edge::inner_offset). */
.island.edge-top,
.island.edge-bottom {
  left: 50%;
  transform: translateX(-50%);
}

.island.edge-top {
  top: 0;
}

.island.edge-bottom {
  bottom: 0;
}

.island.edge-left,
.island.edge-right {
  top: 50%;
  transform: translateY(-50%);
}

.island.edge-left {
  left: 0;
}

.island.edge-right {
  right: 0;
}

.island.expanded {
  border-radius: 28px;
}

/* Çalan şarkının kapak rengi adaya hafifçe siner. */
.island::before {
  content: "";
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: radial-gradient(
    120% 140% at 0% 0%,
    color-mix(in srgb, var(--accent) 28%, transparent),
    transparent 65%
  );
  opacity: 0;
  transition: opacity 0.8s ease;
}

.island.tinted::before {
  opacity: 1;
}

.island > * {
  position: relative;
}

/* ---------- Kompakt ---------- */
.compact {
  height: 100%;
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  padding: 0 16px;
  cursor: grab;
}

.left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.mini-cover {
  width: 22px;
  height: 22px;
  border-radius: 6px;
  object-fit: cover;
}

.eq {
  justify-self: end;
  display: flex;
  align-items: flex-end;
  gap: 2px;
  height: 14px;
}

.eq i {
  width: 3px;
  border-radius: 2px;
  background: var(--accent, var(--text));
  animation: eq 0.9s ease-in-out infinite;
}

.island:not(.tinted) .eq i {
  background: var(--text);
}

.eq i:nth-child(2) {
  animation-delay: -0.3s;
}
.eq i:nth-child(3) {
  animation-delay: -0.6s;
}
.eq i:nth-child(4) {
  animation-delay: -0.15s;
}

@keyframes eq {
  0%,
  100% {
    height: 30%;
  }
  50% {
    height: 100%;
  }
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.18);
  transition: background 0.4s ease;
}

.dot.on {
  box-shadow: 0 0 8px currentColor;
}

.compact-time {
  font-size: 14px;
  font-weight: 600;
}

.compact-focus {
  justify-self: end;
  font-size: 12px;
  color: var(--c-focus);
}

.compact-speed {
  color: var(--c-done);
}

.compact-reminder {
  color: var(--c-waiting);
}

.bell-static {
  margin-right: 2px;
  font-size: 10px;
}

/* Süresi dolan hatırlatıcı: kompakt adada titreyen zil ve metin. */
.compact-alarm {
  max-width: 96px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  color: var(--text);
  font-weight: 600;
  animation: alarm-pulse 1s ease-in-out infinite;
}

.bell {
  display: inline-block;
  margin-right: 3px;
  animation: ring 1s ease-in-out infinite;
}

@keyframes ring {
  0%,
  100% {
    transform: rotate(0);
  }
  20% {
    transform: rotate(-18deg);
  }
  40% {
    transform: rotate(14deg);
  }
  60% {
    transform: rotate(-8deg);
  }
}

@keyframes alarm-pulse {
  50% {
    opacity: 0.6;
  }
}

.alarm-banner {
  position: absolute;
  left: 14px;
  right: 14px;
  bottom: 12px;
  z-index: 5;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 14px;
  background: rgba(30, 30, 34, 0.96);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12), 0 6px 24px rgba(0, 0, 0, 0.5);
  font-size: 12px;
  animation: fade-in 0.2s ease both;
}

.alarm-banner b {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.island.vertical .compact-alarm {
  max-width: 100%;
  font-size: 10px;
}

.tab-badge {
  margin-left: 2px;
  font-size: 8px;
  color: var(--c-focus);
  vertical-align: super;
  line-height: 0;
}

/* Asistan cevap yazarken kompakt adada üç nokta. */
.compact-assistant {
  display: flex;
  gap: 3px;
}

.compact-assistant i {
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--c-focus);
  animation: typing 1.2s ease-in-out infinite;
}

.compact-assistant i:nth-child(2) {
  animation-delay: 0.15s;
}

.compact-assistant i:nth-child(3) {
  animation-delay: 0.3s;
}

@keyframes typing {
  0%,
  60%,
  100% {
    opacity: 0.3;
    transform: translateY(0);
  }
  30% {
    opacity: 1;
    transform: translateY(-2px);
  }
}

/* Sağ ve sol kenarda dikey kompakt ada: üstte durum, ortada saat (saat ve
   dakika alt alta), altta odak sayacı ya da ekolayzır. */
.island.vertical .compact {
  grid-template-columns: none;
  grid-template-rows: 1fr auto 1fr;
  justify-items: center;
  padding: 14px 0;
}

.island.vertical .left {
  align-self: start;
  flex-direction: column;
}

.island.vertical .eq,
.island.vertical .compact-focus {
  justify-self: center;
  align-self: end;
}

.island.vertical .compact-focus {
  font-size: 10px;
}

/* Sağ ve sol kenarda açık ada dikey: başlıkta sekmeler ikinci satıra iner,
   her sayfanın kutucukları alt alta dizilir. Sayfa bileşenlerinin kök
   öğesi (.page) bu bileşenin kapsamlı stiline de dahildir. */
.island.vertical .header {
  grid-template-columns: 1fr auto;
  row-gap: 8px;
}

.island.vertical .header > :nth-child(2) {
  grid-row: 2;
  grid-column: 1 / -1;
  justify-self: center;
}

/* Dikey adada sekme şeridi 360 px'e sığmalı (iç genişlik 332 px, şeridin
   kenar boşluğu ve çerçevesi düşülünce 326 px): sekme sayısı arttıkça daralır. */
.island.vertical .tabs {
  --tab-w: min(46px, calc(326px / var(--tab-count)));
}

.island.vertical .tabs button {
  font-size: 10px;
}

.island.vertical .track > .page {
  flex-direction: column;
}

.island.vertical .track > .page > :deep(*) {
  flex: 1 1 0;
  min-height: 0;
}

/* Güç düğmeleri dikeyde alt alta; simge ve yazı yan yana. */
.island.vertical :deep(.power .buttons) {
  flex-direction: column;
  gap: 8px;
}

.island.vertical :deep(.power-btn) {
  flex-direction: row;
  justify-content: flex-start;
  gap: 12px;
  padding: 0 18px;
}

.stacked {
  display: flex;
  flex-direction: column;
  align-items: center;
  line-height: 1.1;
}

/* ---------- Genişletilmiş ---------- */
.expanded-view {
  height: 100%;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 14px 14px;
  animation: fade-in 0.25s ease 0.1s both;
}

/* Ortadaki sekme şeridi tam ortada kalsın diye iki yan eşit genişlikte. */
.header {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  font-size: 11px;
  color: var(--text-dim);
  cursor: grab;
}

.header-left,
.back {
  justify-self: start;
}

.header-right {
  justify-self: end;
  display: flex;
  align-items: center;
  gap: 8px;
}

/* Başlıktaki yuvarlak simge düğmeleri: kilit ve dişli. */
.icon-btn {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  color: var(--text-dim);
  cursor: pointer;
  transition:
    background 0.2s ease,
    color 0.2s ease;
}

.icon-btn + .icon-btn {
  margin-left: -4px;
}

.icon-btn:hover,
.icon-btn.active {
  background: rgba(255, 255, 255, 0.12);
  color: var(--text);
}

.gear svg {
  transition: transform 0.4s var(--ease);
}

.gear.active svg {
  transform: rotate(60deg);
}

/* Kayan sayfalar. Kutucukların dış parıltısı kırpılmasın diye alan adanın
   iç boşluğuna taşar; sayfalar da adanın kenarına kadar kayar. */
.pages {
  --page-gap: 28px;
  flex: 1;
  min-height: 0;
  margin: -10px -14px -14px;
  padding: 10px 14px 14px;
  /* `hidden` kutu odak/scrollIntoView ile yana kaydırılabiliyor ve sayfalar
     kayıyor; `clip` hiç kaydırılamaz. */
  overflow: clip;
}

.track {
  height: 100%;
  display: flex;
  gap: var(--page-gap);
  transition: transform 0.45s var(--ease);
}

.track {
  transform: translateX(calc(var(--page-index, 0) * (-100% - var(--page-gap))));
}

/* Sekme şeridi: eşit genişlikte düğmeler, altlarında kayan bir hap. */
.tabs {
  --tab-w: 58px;
  position: relative;
  display: flex;
  padding: 2px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.06);
}

.tabs button {
  position: relative;
  width: var(--tab-w);
  padding: 2px 0;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-dim);
  transition: color 0.2s ease;
}

.tabs button:hover,
.tabs button.active {
  color: var(--text);
}

.tab-pill {
  position: absolute;
  top: 2px;
  bottom: 2px;
  left: 2px;
  width: var(--tab-w);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.16);
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
  transform: translateX(calc(var(--tab-index) * var(--tab-w)));
  transition: transform 0.35s var(--ease);
}

.track > .page {
  flex: 0 0 100%;
  /* İçerik (uzun uygulama adları) sayfayı genişletip kaymayı bozmasın. */
  min-width: 0;
  height: 100%;
  transition:
    opacity 0.35s ease,
    filter 0.35s ease;
}

.track > .page[inert] {
  opacity: 0;
  filter: blur(4px);
}

.back {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-left: -4px;
  padding: 2px 8px 2px 4px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
  color: var(--text);
}

.back:hover {
  background: rgba(255, 255, 255, 0.1);
}

.header .chip {
  padding: 2px 9px;
  color: var(--text-dim);
}

.header .chip:hover {
  color: var(--text);
}

/* Kilitliyken sürükleme yok; el imleci de gösterilmez. */
.island.locked .compact,
.island.locked .header {
  cursor: default;
}

.header .chip.danger:hover {
  background: rgba(255, 90, 90, 0.2);
  color: #ff8a8a;
}

.brand {
  font-weight: 700;
  letter-spacing: 0.04em;
  color: var(--text);
}

.music-tile {
  flex: 1.75;
}

.claude-tile {
  flex: 1.35;
}

.tiles {
  flex: 1;
  display: flex;
  gap: 10px;
  min-height: 0;
}

.big {
  font-size: 22px;
  font-weight: 600;
  line-height: 1.1;
  text-align: left;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sub {
  margin-top: 4px;
  font-size: 11px;
  color: var(--text-dim);
}

.row {
  display: flex;
  gap: 6px;
  margin-top: 6px;
}

.chip {
  padding: 3px 9px;
  border-radius: 999px;
  font-size: 11px;
  background: rgba(255, 255, 255, 0.08);
}

.chip:hover {
  background: rgba(255, 255, 255, 0.16);
}

.bar {
  margin-top: 8px;
  height: 3px;
  border-radius: 2px;
  background: rgba(255, 255, 255, 0.08);
  overflow: hidden;
}

.fill {
  height: 100%;
  background: var(--c-focus);
  transition: width 0.25s linear;
}

@keyframes fade-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}
</style>
