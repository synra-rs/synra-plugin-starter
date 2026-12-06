<script setup lang="ts">
import type { DemoState } from './demo'
import { UiFeedback } from '@synra/theme/vue'
import { messageFor } from './demo'

defineProps<{ state: DemoState, completed?: string, queued?: string }>()
</script>

<template>
  <UiFeedback v-if="state.error" tone="error" announce="assertive">
    {{ messageFor(state.error) }}
  </UiFeedback>
  <UiFeedback v-else-if="state.status === 'queued'" announce="polite">
    {{ queued ?? '正在等待电脑处理请求…' }}
  </UiFeedback>
  <UiFeedback v-else-if="state.status === 'completed' && completed" tone="success" announce="polite">
    {{ completed }}
  </UiFeedback>
</template>
