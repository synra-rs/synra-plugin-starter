import type { StarterHost } from './diagnostics'
import { computed, onScopeDispose, ref, shallowRef, watch } from 'vue'

type DemoStatus = 'idle' | 'sending' | 'queued' | 'completed' | 'failed'

export interface DemoState {
  status: DemoStatus
  error?: string
  stage?: string
}

interface DemoTarget {
  host?: StarterHost
  targetId?: string
  targetOnline?: boolean
}

interface RemoteResponse {
  requestId: string
  status: 'pending' | 'ok' | 'error'
  value?: unknown
  code?: string
}

const DEMO_TIMEOUT_MS = 8000
const RESPONSE_TIMEOUT_MS = 7000
const MAX_ARGS_BYTES = 64 * 1024

const messages: Record<string, string> = {
  capability_denied: '当前演示未获授权，请在 Synra 的插件权限中允许对应能力。',
  unsupported: '当前宿主尚未实现这项演示能力。',
  device_offline: '目标电脑已离线，请刷新设备列表后重试。',
  timeout: '等待响应超时。请确认电脑在线后重试。',
  invalid_argument: '请求参数无效，请检查输入后重试。',
  badArgument: '请求参数无效，请检查输入后重试。',
  payload_too_large: '内容超过演示允许的大小限制。',
  empty_content: '剪贴板中没有可传递的文本。',
  clipboard_write_failed: '未能写入本机剪贴板。可以选中下方收到的文本后手动复制。',
  clipboard_read_failed: '无法读取本机剪贴板。可以直接在输入框粘贴文本。',
  internal: '请求未完成，请稍后重试。',
}

function codeOf(reason: unknown): string {
  if (typeof reason === 'object' && reason !== null && 'code' in reason && typeof reason.code === 'string')
    return reason.code
  return reason instanceof Error && reason.message === 'timeout' ? 'timeout' : 'internal'
}

export function messageFor(code: string): string {
  return Object.hasOwn(messages, code) ? messages[code] : messages.internal
}

export function demoFailure(code: string) {
  return Object.assign(new Error(code), { code })
}

export function isSupportedUrl(value: string): boolean {
  if (!/^https?:\/\/\S+$/.test(value) || new TextEncoder().encode(value).length > 2048)
    return false
  try {
    return Boolean(new URL(value).hostname)
  }
  catch {
    return false
  }
}

function remoteResponse(value: unknown): RemoteResponse | undefined {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    return undefined
  const row = value as Record<string, unknown>
  if (typeof row.requestId !== 'string' || !['pending', 'ok', 'error'].includes(String(row.status)))
    return undefined
  return {
    requestId: row.requestId,
    status: row.status as RemoteResponse['status'],
    value: row.value,
    code: typeof row.code === 'string' ? row.code : undefined,
  }
}

async function pollRemote(host: StarterHost, requestId: string, current: () => boolean) {
  while (current()) {
    try {
      const answer = remoteResponse(await host.self.invoke('starter.response-poll', { requestId }))
      if (answer?.requestId === requestId && answer.status !== 'pending')
        return answer
    }
    catch {
      // The remote response may not be available yet. The deadline bounds polling.
    }
    if (current())
      await new Promise(resolve => setTimeout(resolve, 150))
  }
}

/** One request per control. Results remain scoped to the computer that was selected when it began. */
export function useDemoAction(target: DemoTarget, action: string) {
  const state = shallowRef<DemoState>({ status: 'idle' })
  const busy = ref(false)
  const available = computed(() => Boolean(target.host && target.targetId && target.targetOnline))
  let generation = 0

  watch(() => [target.targetId, target.targetOnline], () => {
    generation++
    busy.value = false
    state.value = { status: 'idle' }
  })
  onScopeDispose(() => {
    generation++
  })

  async function run(
    prepare: () => Record<string, unknown> | Promise<Record<string, unknown>>,
    complete?: (value: unknown) => void | Promise<void>,
  ) {
    const { host, targetId } = target
    if (!host || !targetId || !available.value || busy.value)
      return
    const ticket = ++generation
    const current = () => ticket === generation
    busy.value = true
    state.value = { status: 'sending', stage: '正在调用插件动作' }
    let remoteTimer: ReturnType<typeof setTimeout> | undefined
    let expired = false
    const requestTimer = setTimeout(() => {
      expired = true
      if (current())
        state.value = { status: 'failed', error: 'timeout', stage: '插件动作调用超时' }
    }, DEMO_TIMEOUT_MS)
    try {
      const args = await prepare()
      if (!current() || expired)
        return
      const requestId = host.requestId()
      const request = { ...args, target: targetId, requestId }
      if (new TextEncoder().encode(JSON.stringify(request)).length > MAX_ARGS_BYTES)
        throw demoFailure('payload_too_large')
      const queued = await host.self.invoke(action, request)
      if (!current() || expired)
        return
      clearTimeout(requestTimer)
      if (typeof queued !== 'object' || queued === null || !('requestId' in queued) || queued.requestId !== requestId)
        throw demoFailure('internal')
      state.value = { status: 'queued', stage: '正在轮询电脑端响应' }
      let polling = true
      const deadline = new Promise<never>((_, reject) => {
        remoteTimer = setTimeout(() => {
          polling = false
          reject(demoFailure('timeout'))
        }, RESPONSE_TIMEOUT_MS)
      })
      const response = await Promise.race([pollRemote(host, requestId, () => polling && current()), deadline])
      clearTimeout(remoteTimer)
      if (!current())
        return
      if (!response)
        throw demoFailure('timeout')
      if (response.status === 'error')
        throw demoFailure(response.code ?? 'internal')
      await complete?.(response.value)
      if (current())
        state.value = { status: 'completed', stage: '已收到电脑端成功响应' }
    }
    catch (reason) {
      if (current() && !expired) {
        const error = codeOf(reason)
        state.value = { status: 'failed', error, stage: `请求失败 (${error})` }
      }
    }
    finally {
      clearTimeout(requestTimer)
      clearTimeout(remoteTimer)
      if (current())
        busy.value = false
    }
  }

  return { state, busy, available, run }
}

export function safePreview(value: string, max = 160): string {
  const trimmed = value.trim()
  return trimmed.length <= max ? trimmed : `${trimmed.slice(0, max)}…`
}
