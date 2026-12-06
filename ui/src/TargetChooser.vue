<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiDevicePicker, UiFeedback, UiSection } from '@synra/theme/vue'
import { computed, onMounted } from 'vue'
import { useTargets } from './targets'

const props = defineProps<{ host?: StarterHost, state?: ReturnType<typeof useTargets> }>()
const state = props.state ?? useTargets(props.host)
const { computers, selected, pending, error, select, refresh } = state
const messages: Record<string, string> = {
  bridge_unavailable: '请在 Synra 中打开此插件。',
  capability_denied: '设备列表未获授权或页面会话已失效，请在宿主中检查授权后重新打开。',
  invalid_devices: '宿主返回的设备列表格式不正确。',
  too_many_devices: '已配对设备超过当前列表上限，暂时无法选择目标。',
  timeout: '设备列表请求超时；仍在等待宿主结束当前调用。',
  unavailable: '暂时无法读取已配对设备，请稍后刷新。',
}
const devices = computed(() => {
  const counts = new Map<string, number>()
  for (const computer of computers.value)
    counts.set(computer.displayName, (counts.get(computer.displayName) ?? 0) + 1)
  return computers.value.map(computer => ({
    ...computer,
    displayName: (counts.get(computer.displayName) ?? 0) > 1
      ? `${computer.displayName} (${computer.platform} · ${computer.deviceId.slice(-8)})`
      : computer.displayName,
  }))
})
onMounted(refresh)
</script>

<template>
  <UiSection>
    <UiDevicePicker
      id="target-computer"
      :model-value="selected?.deviceId ?? ''"
      :devices="devices"
      :busy="pending"
      :disabled="!host"
      refresh-test-id="refresh-targets"
      allow-offline
      @update:model-value="select"
      @refresh="refresh"
    />
    <UiFeedback v-if="error" tone="error" announce="assertive">
      {{ messages[error] }}
    </UiFeedback>
    <UiFeedback v-else-if="!pending && !computers.length" announce="polite">
      请在 Synra 的设备页配对电脑，再返回这里刷新。
    </UiFeedback>
    <UiFeedback v-else-if="selected && !selected.online" tone="warning" announce="polite">
      已选择 {{ selected.displayName }}，当前离线，无法发送。
    </UiFeedback>
  </UiSection>
</template>
