<script setup lang="ts">
import type { StarterHost } from './diagnostics'
import { UiButton, UiSection } from '@synra/theme/vue'
import { computed, ref } from 'vue'
import { isSupportedUrl, useDemoAction } from './demo'
import DemoFeedback from './DemoFeedback.vue'

const props = defineProps<{ host?: StarterHost, targetId?: string, targetOnline?: boolean }>()
const url = ref('')
const touched = ref(false)
const { state, busy, available, run } = useDemoAction(props, 'starter.open-url')
const valid = computed(() => isSupportedUrl(url.value.trim()))
const invalid = computed(() => touched.value && Boolean(url.value.trim()) && !valid.value)
const presets = [
  ['Starter 源码', 'https://github.com/synra-rs/synra-plugin-starter'],
  ['Synra 文档', 'https://synra-app.dev'],
] as const

function send() {
  touched.value = true
  if (valid.value)
    void run(() => ({ url: url.value.trim() }))
}
</script>

<template>
  <UiSection title="让电脑打开链接">
    <form class="link-form" novalidate @submit.prevent="send">
      <label for="showcase-url">网页地址</label>
      <div class="action-row">
        <input
          id="showcase-url"
          v-model="url"
          class="synra-input"
          type="url"
          inputmode="url"
          placeholder="https://example.com"
          autocomplete="url"
          :aria-invalid="invalid || undefined"
          :aria-describedby="invalid ? 'showcase-url-error' : undefined"
          @blur="touched = true"
        >
        <UiButton type="submit" variant="primary" :disabled="!available || !valid || busy" :aria-busy="busy">
          {{ busy ? '正在发送…' : '在电脑上打开' }}
        </UiButton>
      </div>
      <p v-if="invalid" id="showcase-url-error" class="field-error">
        请输入以 https:// 或 http:// 开头的完整网址。
      </p>
    </form>
    <div class="preset-row">
      <UiButton v-for="preset in presets" :key="preset[0]" variant="quiet" @click="url = preset[1]">
        {{ preset[0] }}
      </UiButton>
    </div>
    <DemoFeedback :state="state" completed="电脑已打开链接。" />
    <details class="starter-disclosure">
      <summary>链接权限与请求详情</summary>
      <p>操作需要目标电脑允许打开网页。</p>
      <p v-if="state.stage">
        {{ state.stage }}
      </p>
    </details>
  </UiSection>
</template>
