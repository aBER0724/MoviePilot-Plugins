import { Scroll, Text, View, signal } from "nsh";
import { Input } from "nsh/base";
import { ActionButton } from "./ui";

export function LoginScreen(props: {
  busy: boolean;
  error: string;
  onLogin: (code: string) => void;
}) {
  const code = signal("");

  function submit(value: string) {
    props.onLogin(value);
  }

  return (
    <View class="flex-1 bg-zinc-50 pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] dark:bg-zinc-950">
      <Scroll
        style={{ flex: 1 }}
        contentStyle={{
          flexGrow: 1,
          justifyContent: "center",
          paddingHorizontal: 24,
          paddingVertical: 32,
        }}
        keyboardDismissMode="on-drag"
      >
        <View class="gap-5">
          <View class="items-center gap-3">
            <View class="h-16 w-16 items-center justify-center rounded-2xl bg-emerald-600 shadow-lg dark:bg-emerald-500">
              <Text class="text-3xl font-bold text-white">E</Text>
            </View>
            <View class="items-center gap-1">
              <Text class="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50">
                Emby 门户
              </Text>
              <Text class="text-sm text-zinc-500 dark:text-zinc-400">
                订阅追踪 · 媒体库浏览 · 一键点片
              </Text>
            </View>
          </View>

          <View class="gap-3 rounded-3xl border border-zinc-200 bg-white p-5 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
            <View class="gap-1">
              <Text class="text-base font-semibold text-zinc-900 dark:text-zinc-50">
                使用绑定码登录
              </Text>
              <Text class="text-xs leading-5 text-zinc-500 dark:text-zinc-400">
                在微信公众号「公众号订阅」发送「绑定」，把回复的 6 位绑定码填在下面。
              </Text>
            </View>
            <Input
              testID="login-code"
              value={code()}
              onChange={({ value }) =>
                code.set(value.replace(/\D/g, "").slice(0, 6))
              }
              onSubmit={({ text }) => submit(text)}
              placeholder="6 位绑定码"
              keyboardType="number-pad"
              maxLength={6}
              autoComplete="one-time-code"
              class="rounded-xl border border-zinc-200 bg-zinc-50 px-4 text-center text-lg font-semibold tracking-widest text-zinc-900 placeholder:text-zinc-400 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              style={{ height: 52 }}
            />
            <If when={props.error}>
              <Text class="text-xs font-medium text-red-600 dark:text-red-400">
                {props.error}
              </Text>
            </If>
            <ActionButton
              label="登录"
              busy={props.busy}
              onPress={() => submit(code())}
            />
          </View>

          <View class="items-center gap-1 px-4">
            <Text class="text-center text-xs leading-5 text-zinc-400 dark:text-zinc-500">
              公众号白名单用户或已关联 Emby 的用户可登录。绑定码 5 分钟内有效且只能使用一次。
            </Text>
            <Text class="text-center text-xs leading-5 text-zinc-400 dark:text-zinc-500">
              还没有 Emby 账号？在公众号发送「/emby」完成注册。
            </Text>
          </View>
        </View>
      </Scroll>
    </View>
  );
}
