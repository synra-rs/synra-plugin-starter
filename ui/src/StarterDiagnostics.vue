<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiButton, UiFeedback, UiSection } from '@synra/theme/vue'
import { computed } from 'vue'
import { useDiagnostics } from './diagnostics'

const props = defineProps<{ host?: StarterHost }>()
const { report, pending, traces, error, message, run } = useDiagnostics(props.host)
const context = computed(() => {
  if (!props.host)
    return undefined
  try {
    return { platform: props.host.env.platform(), appVersion: props.host.env.appVersion() }
  }
  catch {
    return undefined
  }
})
</script>

<template>
  <div class="starter-panel">
    <UiSection title="本机诊断" description="检查插件组件、宿主版本和运行环境。">
      <template #actions>
        <UiButton data-testid="run-diagnostics" variant="primary" :disabled="!host || pending" :aria-busy="pending" @click="run">
          {{ pending ? '正在诊断…' : '运行诊断' }}
        </UiButton>
      </template>
      <UiFeedback v-if="error" tone="error" announce="assertive">
        {{ message() }}
      </UiFeedback>
      <UiFeedback v-else-if="report" tone="success" announce="polite">
        诊断完成。
      </UiFeedback>
      <dl v-if="context || report" class="diagnostic-data">
        <template v-if="context">
          <dt>平台</dt><dd>{{ context.platform }}</dd>
          <dt>应用版本</dt><dd>{{ context.appVersion }}</dd>
        </template>
        <template v-if="report">
          <dt>插件</dt><dd>{{ report.pluginId }}</dd>
          <dt>插件版本</dt><dd>{{ report.pluginVersion }}</dd>
          <dt>WIT 契约</dt><dd>{{ report.contractVersion }}</dd>
          <dt>宿主 SDK</dt><dd>{{ report.hostSdkVersion }}</dd>
          <dt>宿主形态</dt><dd>{{ report.hostKind }}</dd>
          <dt>语言</dt><dd>{{ report.locale }}</dd>
          <dt>主题</dt><dd>{{ report.darkMode ? '深色' : '浅色' }}</dd>
        </template>
      </dl>
    </UiSection>

    <UiSection title="最近的诊断请求" description="保留最近 8 次诊断的结果代码与耗时。">
      <p v-if="!traces.length" class="starter-hint">
        还没有诊断记录。
      </p>
      <ol v-else class="trace-list">
        <li v-for="trace in traces" :key="trace.id">
          <span>请求 {{ trace.id }}</span><code>{{ trace.code }}</code><span>{{ trace.elapsedMs }} ms</span>
        </li>
      </ol>
    </UiSection>
  </div>
</template>
