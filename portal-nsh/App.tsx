import { Storage, Text, View, mount, signal } from "nsh";
import {
  ApiError,
  TOKEN_KEY,
  portalLogin,
  portalLogout,
  portalMe,
  type User,
} from "./src/api";
import { EmbyScreen } from "./src/EmbyScreen";
import { LoginScreen } from "./src/LoginScreen";
import { ProfileScreen } from "./src/ProfileScreen";
import { SearchScreen } from "./src/SearchScreen";
import { SubscriptionsScreen } from "./src/SubscriptionsScreen";

type TabId = "subscriptions" | "emby" | "search" | "profile";

function NavTab(props: {
  label: string;
  active: boolean;
  onPress: () => void;
}) {
  return (
    <View
      role="button"
      onPress={props.onPress}
      class={
        props.active
          ? "flex-1 items-center gap-1 rounded-xl bg-emerald-50 py-2 dark:bg-emerald-950/40"
          : "flex-1 items-center gap-1 rounded-xl py-2 active:bg-zinc-100 dark:active:bg-zinc-900"
      }
    >
      <View
        class={
          props.active
            ? "h-1 w-4 rounded-full bg-emerald-600 dark:bg-emerald-400"
            : "h-1 w-4 rounded-full bg-transparent"
        }
      />
      <Text
        class={
          props.active
            ? "text-xs font-semibold text-emerald-700 dark:text-emerald-300"
            : "text-xs font-medium text-zinc-500 dark:text-zinc-400"
        }
      >
        {props.label}
      </Text>
    </View>
  );
}

function MainPortal(props: {
  token: string;
  user: User;
  onLogout: () => void;
}) {
  const tab = signal<TabId>("subscriptions");
  return (
    <View class="flex-1 bg-zinc-50 pt-[env(safe-area-inset-top)] dark:bg-zinc-950">
      <View class="flex-1">
        <If when={tab() === "subscriptions"}>
          <SubscriptionsScreen
            token={props.token}
            onGoSearch={() => tab.set("search")}
          />
        </If>
        <If when={tab() === "emby"}>
          <EmbyScreen token={props.token} />
        </If>
        <If when={tab() === "search"}>
          <SearchScreen token={props.token} />
        </If>
        <If when={tab() === "profile"}>
          <ProfileScreen user={props.user} onLogout={props.onLogout} />
        </If>
      </View>
      <View class="flex-row gap-1 border-t border-zinc-200 bg-white px-2 pt-1 pb-[env(safe-area-inset-bottom)] dark:border-zinc-800 dark:bg-zinc-950">
        <NavTab
          label="订阅"
          active={tab() === "subscriptions"}
          onPress={() => tab.set("subscriptions")}
        />
        <NavTab
          label="媒体库"
          active={tab() === "emby"}
          onPress={() => tab.set("emby")}
        />
        <NavTab
          label="搜索"
          active={tab() === "search"}
          onPress={() => tab.set("search")}
        />
        <NavTab
          label="我的"
          active={tab() === "profile"}
          onPress={() => tab.set("profile")}
        />
      </View>
    </View>
  );
}

function App() {
  const booting = signal(true);
  const token = signal("");
  const user = signal<User | null>(null);
  const loginBusy = signal(false);
  const loginError = signal("");

  async function login(rawCode: string) {
    const code = rawCode.replace(/\D/g, "");
    if (code.length !== 6) {
      loginError.set("请输入 6 位绑定码");
      return;
    }
    if (loginBusy()) return;
    loginBusy.set(true);
    loginError.set("");
    try {
      const result = await portalLogin(code);
      try {
        await Storage.setItem(TOKEN_KEY, result.token);
      } catch {
        // 存储不可用时仍保持本次会话
      }
      token.set(result.token);
      user.set(result.user);
    } catch (err) {
      loginError.set(err instanceof Error ? err.message : "登录失败，请重试");
    } finally {
      loginBusy.set(false);
    }
  }

  async function logout() {
    const current = token();
    token.set("");
    user.set(null);
    loginError.set("");
    try {
      await Storage.removeItem(TOKEN_KEY);
    } catch {
      // 忽略存储清理失败
    }
    if (current) {
      try {
        await portalLogout(current);
      } catch {
        // 本地已退出，服务端会话会自然过期
      }
    }
  }

  void (async () => {
    try {
      const saved = await Storage.getItem(TOKEN_KEY);
      if (saved) {
        try {
          const me = await portalMe(saved);
          token.set(saved);
          user.set(me);
        } catch (err) {
          if (err instanceof ApiError && err.status === 401) {
            try {
              await Storage.removeItem(TOKEN_KEY);
            } catch {
              // 忽略
            }
          } else {
            loginError.set(
              err instanceof Error ? err.message : "自动登录失败，请重新登录",
            );
          }
        }
      }
    } catch {
      // 读取存储失败时按未登录处理
    }
    booting.set(false);
  })();

  return (
    <View class="flex-1 bg-zinc-50 dark:bg-zinc-950">
      <If when={booting()}>
        <View class="flex-1 items-center justify-center gap-3 bg-zinc-50 dark:bg-zinc-950">
          <View class="h-14 w-14 items-center justify-center rounded-2xl bg-emerald-600 dark:bg-emerald-500">
            <Text class="text-2xl font-bold text-white">E</Text>
          </View>
          <Text class="text-sm text-zinc-500 dark:text-zinc-400">
            正在加载 Emby 门户…
          </Text>
        </View>
      </If>
      <If when={!booting() && !user()}>
        <LoginScreen
          busy={loginBusy()}
          error={loginError()}
          onLogin={(code) => void login(code)}
        />
      </If>
      <If when={!booting() && user()}>
        <MainPortal
          token={token()}
          user={user()!}
          onLogout={() => void logout()}
        />
      </If>
    </View>
  );
}

mount(App);
