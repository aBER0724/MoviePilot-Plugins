import { Scroll, Text, View, signal } from "nsh";
import { fetchSubscriptions, type Subscription } from "./api";
import {
  EmptyState,
  ErrorBanner,
  LoadingHint,
  PageHeader,
  Poster,
} from "./ui";

function SubscriptionCard(props: { item: Subscription }) {
  const item = () => props.item;
  const seasonLabel = () => {
    const value = item();
    if (value.type === "电视剧" && value.season) {
      return `第 ${value.season} 季`;
    }
    return "";
  };
  const progress = () => {
    const value = item();
    const total = value.total_episode;
    const lack = value.lack_episode;
    if (typeof total === "number" && total > 0) {
      if (typeof lack === "number") {
        const done = Math.max(0, total - lack);
        return `已更新 ${done}/${total} 集`;
      }
      return `目标 ${total} 集`;
    }
    if (typeof lack === "number" && lack > 0) {
      return `还差 ${lack} 集`;
    }
    return "";
  };
  return (
    <View class="mx-5 mb-3 flex-row gap-3 rounded-2xl border border-zinc-200 bg-white p-3 dark:border-zinc-800 dark:bg-zinc-900">
      <Poster src={item().poster} width={68} height={102} radius={12} />
      <View class="flex-1 gap-1">
        <View class="flex-row items-start gap-2">
          <Text
            class="line-clamp-2 flex-1 text-base font-semibold leading-5 text-zinc-900 dark:text-zinc-50"
          >
            {item().name || "未命名订阅"}
          </Text>
          <If when={item().state}>
            <View class="rounded-md bg-emerald-50 px-1.5 py-0.5 dark:bg-emerald-950/50">
              <Text class="text-xs font-medium text-emerald-700 dark:text-emerald-300">
                {item().state}
              </Text>
            </View>
          </If>
        </View>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <If when={item().year}>
            <Text class="text-xs text-zinc-500 dark:text-zinc-400">
              {item().year}
            </Text>
          </If>
          <Text class="text-xs text-zinc-500 dark:text-zinc-400">
            {item().type || "未知"}
          </Text>
          <If when={seasonLabel()}>
            <Text class="text-xs text-zinc-500 dark:text-zinc-400">
              {seasonLabel()}
            </Text>
          </If>
          <If when={typeof item().vote === "number" && item().vote! > 0}>
            <Text class="text-xs font-medium text-amber-600 dark:text-amber-400">
              ★ {item().vote?.toFixed(1)}
            </Text>
          </If>
        </View>
        <If when={progress()}>
          <Text class="text-xs font-medium text-emerald-700 dark:text-emerald-300">
            {progress()}
          </Text>
        </If>
        <If when={item().description}>
          <Text
            class="line-clamp-2 text-xs leading-4 text-zinc-500 dark:text-zinc-400"
          >
            {item().description}
          </Text>
        </If>
        <If when={item().last_update || item().date}>
          <Text class="text-xs text-zinc-400 dark:text-zinc-500">
            更新于 {item().last_update || item().date}
          </Text>
        </If>
      </View>
    </View>
  );
}

export function SubscriptionsScreen(props: {
  token: string;
  onGoSearch: () => void;
}) {
  const items = signal<Subscription[]>([]);
  const loading = signal(true);
  const refreshing = signal(false);
  const error = signal("");

  async function load(showSpinner: boolean) {
    if (showSpinner) {
      loading.set(true);
    }
    error.set("");
    try {
      const result = await fetchSubscriptions(props.token);
      items.set(result.items ?? []);
    } catch (err) {
      error.set(err instanceof Error ? err.message : "读取订阅失败");
    } finally {
      loading.set(false);
      refreshing.set(false);
    }
  }

  void load(true);

  return (
    <View class="flex-1">
      <PageHeader
        title="我的订阅"
        subtitle={`共 ${items().length} 部订阅`}
        trailing={
          <View
            role="button"
            onPress={() => {
              refreshing.set(true);
              void load(false);
            }}
            class="rounded-lg px-2 py-1 active:opacity-60"
          >
            <Text class="text-sm font-medium text-emerald-600 dark:text-emerald-400">
              刷新
            </Text>
          </View>
        }
      />
      <If when={error()}>
        <ErrorBanner message={error()} onRetry={() => void load(true)} />
      </If>
      <If when={loading() && items().length === 0}>
        <LoadingHint text="正在读取订阅…" />
      </If>
      <Scroll
        style={{ flex: 1 }}
        refreshing={refreshing()}
        onRefresh={() => {
          refreshing.set(true);
          void load(false);
        }}
        contentStyle={{ paddingBottom: 24 }}
      >
        <If
          when={!loading() && items().length === 0 && !error()}
          else={null}
        >
          <EmptyState
            icon="🍿"
            title="还没有订阅"
            hint="去搜索一部想看的电影或剧集，添加后会自动追更。"
            actionLabel="去搜索"
            onAction={props.onGoSearch}
          />
        </If>
        <Each of={items()}>
          {(item) => <SubscriptionCard item={item()} />}
        </Each>
      </Scroll>
    </View>
  );
}
