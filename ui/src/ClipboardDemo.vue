<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiButton, UiSection } from '@synra/theme/vue'
import { ref, watch } from 'vue'
import { demoFailure, safePreview, useDemoAction } from './demo'
import DemoFeedback from './DemoFeedback.vue'

const props = defineProps<{ host?: StarterHost, targetId?: string, targetOnline?: boolean }>()
const MAX_CLIPBOARD_BYTES = 64 * 1024
const localText = ref('')
const received = ref('')
const sent = ref('')
const read = useDemoAction(props, 'starter.clipboard-read-selection')
const write = useDemoAction(props, 'starter.clipboard-write')

watch(() => props.targetId, () => {
  received.value = ''
  sent.value = ''
})

async function copyLocally(text: string) {
  if (props.host?.clipboard) {
    try {
      await props.host.clipboard.write(text)
      return
    }
    catch {
      // Browser-backed WebViews can grant local clipboard access independently.
    }
  }
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text)
      return
    }
    catch {
      // Select the returned text manually if the fallback is also unavailable.
    }
  }
  const field = document.createElement('textarea')
  const focused = document.activeElement
  field.value = text
  field.readOnly = true
  field.style.position = 'fixed'
  field.style.opacity = '0'
  document.body.append(field)
  try {
    field.select()
    if (document.execCommand('copy'))
      return
  }
  catch {
    // Some WebViews disallow copying from an inactive document.
  }
  finally {
    field.remove()
    if (focused instanceof HTMLElement)
      focused.focus()
  }
  throw demoFailure('clipboard_write_failed')
}

function readFromComputer() {
  received.value = ''
  void read.run(() => ({}), async (value) => {
    if (value === null)
      throw demoFailure('empty_content')
    if (typeof value !== 'string')
      throw demoFailure('internal')
    if (new TextEncoder().encode(value).length > MAX_CLIPBOARD_BYTES)
      throw demoFailure('payload_too_large')
    received.value = value
    await copyLocally(value)
  })
}

async function prepareText() {
  let text = localText.value
  if (!text) {
    try {
      if (props.host?.clipboard)
        text = await props.host.clipboard.read()
      else if (navigator.clipboard)
        text = await navigator.clipboard.readText()
      else
        throw demoFailure('clipboard_read_failed')
    }
    catch {
      throw demoFailure('clipboard_read_failed')
    }
  }
  if (!text.trim())
    throw demoFailure('empty_content')
  if (new TextEncoder().encode(text).length > MAX_CLIPBOARD_BYTES)
    throw demoFailure('payload_too_large')
  return text
}

function sendToComputer() {
  sent.value = ''
  let text = ''
  void write.run(async () => {
    text = await prepareText()
    return { text }
  }, () => {
    sent.value = safePreview(text)
  })
}
</script>

<template>
  <UiSection title="剪贴板">
    <div class="clipboard-directions">
      <div class="clipboard-direction">
        <h3>电脑到此设备</h3>
        <p class="starter-hint">
          将电脑剪贴板中的文本复制到此设备。
        </p>
        <UiButton variant="default" :disabled="!read.available.value || read.busy.value" :aria-busy="read.busy.value" @click="readFromComputer">
          {{ read.busy.value ? '正在读取…' : '复制电脑剪贴板' }}
        </UiButton>
        <DemoFeedback :state="read.state.value" completed="已复制到本机剪贴板。" />
        <pre v-if="received" class="received-text" tabindex="0" aria-label="收到的文本">{{ received }}</pre>
      </div>

      <div class="clipboard-direction">
        <h3>此设备到电脑</h3>
        <label for="clipboard-preview">发送文本</label>
        <textarea id="clipboard-preview" v-model="localText" class="synra-input" rows="3" placeholder="留空时读取本机剪贴板" />
        <UiButton variant="default" :disabled="!write.available.value || write.busy.value" :aria-busy="write.busy.value" @click="sendToComputer">
          {{ write.busy.value ? '正在发送…' : '发送到电脑剪贴板' }}
        </UiButton>
        <DemoFeedback :state="write.state.value" completed="已写入电脑剪贴板。" />
        <p v-if="sent" class="starter-hint sent-preview">
          已发送的文本：{{ sent }}
        </p>
      </div>
    </div>
    <details class="starter-disclosure">
      <summary>剪贴板权限与请求详情</summary>
      <p>读取和写入剪贴板需要设备分别授权。诊断记录仅保留运行状态。</p>
      <p v-if="read.state.value.stage">
        读取 {{ read.state.value.stage }}
      </p>
      <p v-if="write.state.value.stage">
        写入 {{ write.state.value.stage }}
      </p>
    </details>
  </UiSection>
</template>
