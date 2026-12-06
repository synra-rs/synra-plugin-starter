<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiPage, UiSection } from '@synra/theme/vue'
import { onMounted, onScopeDispose, ref } from 'vue'
import AppDock from './AppDock.vue'
import ClipboardDemo from './ClipboardDemo.vue'
import { windowHost } from './diagnostics'
import OpenLinkDemo from './OpenLinkDemo.vue'
import StarterDiagnostics from './StarterDiagnostics.vue'
import TargetChooser from './TargetChooser.vue'
import { useTargets } from './targets'

const props = defineProps<{ host?: StarterHost }>()
const tabs = [
  { id: 'demo', label: '演示' },
  { id: 'diagnostics', label: '诊断' },
  { id: 'reference', label: '开发参考' },
] as const
type Tab = typeof tabs[number]['id']

const host = props.host ?? windowHost()
const activeTab = ref<Tab>('demo')
const targets = useTargets(host)
const selected = targets.selected

function syncTab() {
  const hash = window.location.hash.slice(1)
  const legacyReference = ['home', 'developer', 'about'].includes(hash)
  activeTab.value = tabs.find(tab => tab.id === hash)?.id ?? (legacyReference ? 'reference' : 'demo')
}

onMounted(() => {
  if (host)
    document.documentElement.dataset.theme = host.env.darkMode() ? 'dark' : 'light'
  syncTab()
  window.addEventListener('hashchange', syncTab)
})
onScopeDispose(() => window.removeEventListener('hashchange', syncTab))
</script>

<template>
  <UiPage title="Starter" description="在已配对的设备之间打开链接、传递文本和启动应用。" class="starter-page">
    <nav class="starter-tabs" aria-label="Starter 导航">
      <a
        v-for="tab in tabs"
        :key="tab.id"
        :href="`#${tab.id}`"
        :aria-current="activeTab === tab.id ? 'page' : undefined"
        @click="activeTab = tab.id"
      >{{ tab.label }}</a>
    </nav>

    <div v-show="activeTab === 'demo'" class="starter-panel">
      <TargetChooser :host="host" :state="targets" />
      <OpenLinkDemo :host="host" :target-id="selected?.deviceId" :target-online="selected?.online" />
      <ClipboardDemo :host="host" :target-id="selected?.deviceId" :target-online="selected?.online" />
      <AppDock :host="host" :target-id="selected?.deviceId" :target-online="selected?.online" />
    </div>

    <StarterDiagnostics v-show="activeTab === 'diagnostics'" :host="host" />

    <UiSection v-show="activeTab === 'reference'" title="插件如何调用设备能力">
      <ol class="reference-steps">
        <li><strong>插件页面</strong><span>收集输入和你选择的目标设备。</span></li>
        <li><strong>Rust / Wasm 组件</strong><span>校验链接、设备、文本长度和应用标识。</span></li>
        <li><strong>Synra 宿主</strong><span>检查操作权限和设备连接。</span></li>
        <li><strong>目标电脑</strong><span>打开网页、操作剪贴板或启动获准的应用。</span></li>
      </ol>
      <dl class="diagnostic-data">
        <dt>文档</dt><dd><code>synra-app.dev</code></dd>
        <dt>源码</dt><dd><code>github.com/synra-rs/synra-plugin-starter</code></dd>
      </dl>
    </UiSection>
  </UiPage>
</template>
