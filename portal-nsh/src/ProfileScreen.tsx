import { Scroll, Text, View } from "nsh";
import type { User } from "./api";
import { ActionButton, PageHeader } from "./ui";

export function ProfileScreen(props: {
  user: User;
  onLogout: () => void;
}) {
  const initial = () => {
    const name = (props.user.username || "E").trim();
    return name.slice(0, 1).toUpperCase();
  };
  return (
    <View class="flex-1">
      <PageHeader title="我的" subtitle="Emby 账号与门户设置" />
      <Scroll style={{ flex: 1 }} contentStyle={{ paddingBottom: 28 }}>
        <View class="mx-5 flex-row items-center gap-4 rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
          <View class="h-14 w-14 items-center justify-center rounded-full bg-emerald-600 dark:bg-emerald-500">
            <Text class="text-xl font-bold text-white">{initial()}</Text>
          </View>
          <View class="flex-1 gap-1">
            <Text class="text-lg font-semibold text-zinc-900 dark:text-zinc-50">
              {props.user.username}
            </Text>
            <View class="flex-row items-center gap-1.5">
              <View class="h-2 w-2 rounded-full bg-emerald-500" />
              <Text class="text-xs text-zinc-500 dark:text-zinc-400">
                已授权门户访问{props.user.server ? ` · ${props.user.server}` : ""}
              </Text>
            </View>
          </View>
        </View>

        <View class="mx-5 mt-3 gap-2 rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
          <Text class="text-sm font-semibold text-zinc-900 dark:text-zinc-50">
            登录与权限
          </Text>
          <Text class="text-xs leading-5 text-zinc-500 dark:text-zinc-400">
            门户对公众号白名单用户或已关联 Emby 的公众号用户开放。退出登录或更换设备时，在微信公众号「公众号订阅」发送「绑定」获取 6 位绑定码，再回到登录页输入即可。
          </Text>
          <Text class="text-xs leading-5 text-zinc-500 dark:text-zinc-400">
            已关联 Emby 的账号被删除后，门户登录会自动失效；白名单用户不受影响。
          </Text>
        </View>

        <View class="mx-5 mt-3 gap-2 rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
          <Text class="text-sm font-semibold text-zinc-900 dark:text-zinc-50">
            关于
          </Text>
          <Text class="text-xs leading-5 text-zinc-500 dark:text-zinc-400">
            Emby 门户 · Native Shell 构建 · MoviePilot 订阅与媒体库整合
          </Text>
        </View>

        <View class="mx-5 mt-4">
          <ActionButton
            label="退出登录"
            tone="danger"
            onPress={props.onLogout}
          />
        </View>
      </Scroll>
    </View>
  );
}
