<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiButton, UiSection } from '@synra/theme/vue'
import { ref, watch } from 'vue'
import { demoFailure, useDemoAction } from './demo'
import DemoFeedback from './DemoFeedback.vue'

interface AppEntry { id: string, name: string, icon?: string }

const props = defineProps<{ host?: StarterHost, targetId?: string, targetOnline?: boolean }>()
const apps = ref<AppEntry[]>([])
const launching = ref('')
const list = useDemoAction(props, 'starter.apps-list')
const open = useDemoAction(props, 'starter.apps-open')

function parseApps(value: unknown): AppEntry[] {
  if (!Array.isArray(value))
    throw demoFailure('internal')
  const entries: AppEntry[] = []
  const seen = new Set<string>()
  for (const item of value) {
    if (typeof item !== 'object' || item === null || !('id' in item) || !('name' in item))
      continue
    if (typeof item.id !== 'string' || !item.id || typeof item.name !== 'string' || !item.name || seen.has(item.id))
      continue
    seen.add(item.id)
    entries.push({ id: item.id, name: item.name, icon: 'icon' in item && typeof item.icon === 'string' ? item.icon : undefined })
    if (entries.length === 64)
      break
  }
  return entries
}

function refresh() {
  return list.run(() => ({}), (value) => {
    apps.value = parseApps(value)
  })
}

function launch(app: AppEntry) {
  if (!open.available.value || open.busy.value)
    return
  launching.value = app.name
  void open.run(() => ({ appId: app.id }))
}

watch(() => [props.targetId, props.targetOnline], () => {
  apps.value = []
  launching.value = ''
  if (list.available.value)
    void refresh()
}, { immediate: true })
</script>

<template>
  <UiSection title="电脑应用">
    <template #actions>
      <UiButton variant="default" :disabled="!list.available.value || list.busy.value" :aria-busy="list.busy.value" @click="refresh">
        {{ list.busy.value ? '正在读取…' : '刷新应用' }}
      </UiButton>
    </template>
    <div v-if="apps.length" class="app-grid">
      <UiButton
        v-for="app in apps"
        :key="app.id"
        class="app-tile"
        variant="default"
        :disabled="!open.available.value || open.busy.value"
        :aria-label="`在电脑上打开 ${app.name}`"
        @click="launch(app)"
      >
        <span class="app-symbol" aria-hidden="true">{{ app.icon || '▦' }}</span>
        <span>{{ app.name }}</span>
      </UiButton>
    </div>
    <p v-else-if="!list.available.value" class="starter-hint">
      选择一台在线电脑后会读取可打开的应用。
    </p>
    <p v-else-if="list.state.value.status === 'completed'" class="starter-hint">
      这台电脑没有分享可打开的应用。
    </p>
    <DemoFeedback :state="list.state.value" queued="正在等待电脑返回应用列表…" />
    <DemoFeedback :state="open.state.value" :completed="`电脑已打开「${launching}」。`" />
    <details class="starter-disclosure">
      <summary>应用权限与请求详情</summary>
      <p>列表由电脑端维护。只能启动电脑分享的应用。</p>
      <p v-if="list.state.value.stage">
        应用列表 {{ list.state.value.stage }}
      </p>
      <p v-if="open.state.value.stage">
        打开应用 {{ open.state.value.stage }}
      </p>
    </details>
  </UiSection>
</template>
