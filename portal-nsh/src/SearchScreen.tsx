import { Scroll, Text, View, computed, signal } from "nsh";
import { Input } from "nsh/base";
import {
  searchMedia,
  subscribeMedia,
  type Candidate,
} from "./api";
import {
  ActionButton,
  Chip,
  EmptyState,
  ErrorBanner,
  LoadingHint,
  PageHeader,
  Poster,
} from "./ui";

function SearchResultCard(props: { token: string; item: Candidate }) {
  const item = () => props.item;
  const selectedSeason = signal(1);
  const busy = signal(false);
  const feedback = signal("");
  const feedbackOk = signal(true);
  const isTV = computed(() => item().type === "电视剧");
  const seasonCount = computed(() => {
    const raw = item().number_of_seasons ?? 1;
    const count = typeof raw === "number" && raw > 0 ? Math.floor(raw) : 1;
    return Math.max(1, Math.min(count, 30));
  });
  const seasonOptions = computed(() =>
    Array.from({ length: seasonCount() }, (_, index) => index + 1),
  );

  async function add() {
    if (busy()) return;
    busy.set(true);
    feedback.set("");
    try {
      const result = await subscribeMedia(
        props.token,
        item(),
        isTV() ? selectedSeason() : null,
      );
      feedbackOk.set(result.added || result.exists);
      feedback.set(result.message || (result.added ? "已添加订阅" : "操作完成"));
    } catch (err) {
      feedbackOk.set(false);
      feedback.set(err instanceof Error ? err.message : "添加订阅失败");
    } finally {
      busy.set(false);
    }
  }

  return (
    <View class="mx-5 mb-3 flex-row gap-3 rounded-2xl border border-zinc-200 bg-white p-3 dark:border-zinc-800 dark:bg-zinc-900">
      <Poster src={item().poster} width={84} height={126} radius={12} />
      <View class="flex-1 gap-1.5">
        <View class="gap-1">
          <Text
            class="line-clamp-2 text-base font-semibold leading-5 text-zinc-900 dark:text-zinc-50"
          >
            {item().title}
          </Text>
          <View class="flex-row flex-wrap items-center gap-1.5">
            <If when={item().year}>
              <Text class="text-xs text-zinc-500 dark:text-zinc-400">
                {item().year}
              </Text>
            </If>
            <Text class="text-xs text-zinc-500 dark:text-zinc-400">
              {item().type || "未知"}
            </Text>
            <If when={typeof item().vote === "number" && item().vote! > 0}>
              <Text class="text-xs font-medium text-amber-600 dark:text-amber-400">
                ★ {item().vote?.toFixed(1)}
              </Text>
            </If>
          </View>
        </View>
        <If when={item().overview}>
          <Text
            class="line-clamp-2 text-xs leading-4 text-zinc-500 dark:text-zinc-400"
          >
            {item().overview}
          </Text>
        </If>
        <If when={isTV() && seasonCount() > 1}>
          <View class="gap-1 pt-0.5">
            <Text class="text-xs text-zinc-500 dark:text-zinc-400">
              选择季数
            </Text>
            <View class="flex-row flex-wrap gap-1.5">
              <Each of={seasonOptions()}>
                {(season) => (
                  <Chip
                    label={`第${season()}季`}
                    active={selectedSeason() === season()}
                    onPress={() => selectedSeason.set(season())}
                  />
                )}
              </Each>
            </View>
          </View>
        </If>
        <View class="pt-1">
          <ActionButton
            label={isTV() && seasonCount() > 1 ? `订阅第 ${selectedSeason()} 季` : "添加订阅"}
            busy={busy()}
            onPress={() => void add()}
          />
        </View>
        <If when={feedback()}>
          <Text
            class={
              feedbackOk()
                ? "text-xs font-medium text-emerald-700 dark:text-emerald-300"
                : "text-xs font-medium text-red-600 dark:text-red-400"
            }
          >
            {feedback()}
          </Text>
        </If>
      </View>
    </View>
  );
}

export function SearchScreen(props: { token: string }) {
  const query = signal("");
  const results = signal<Candidate[]>([]);
  const searched = signal(false);
  const searching = signal(false);
  const error = signal("");
  const lastKeyword = signal("");

  async function runSearch(keyword: string) {
    const text = keyword.trim();
    if (!text) {
      error.set("请输入要搜索的片名");
      return;
    }
    if (searching()) return;
    searching.set(true);
    error.set("");
    try {
      const result = await searchMedia(props.token, text);
      results.set(result.items ?? []);
      lastKeyword.set(text);
      searched.set(true);
    } catch (err) {
      error.set(err instanceof Error ? err.message : "搜索失败");
      results.set([]);
      searched.set(true);
    } finally {
      searching.set(false);
    }
  }

  return (
    <View class="flex-1">
      <PageHeader
        title="搜索订阅"
        subtitle="搜索电影或剧集，添加到 MoviePilot 自动追更"
      />
      <View class="mx-5 mb-3 flex-row items-center gap-2">
        <Input
          testID="search-query"
          value={query()}
          onChange={({ value }) => query.set(value)}
          onSubmit={({ text }) => {
            query.set(text);
            void runSearch(text);
          }}
          placeholder="输入片名，例如：三体"
          returnKeyType="search"
          autoCorrect={false}
          class="flex-1 rounded-xl border border-zinc-200 bg-white px-3 text-sm text-zinc-900 placeholder:text-zinc-400 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
          style={{ height: 42 }}
        />
        <View
          role="button"
          onPress={() => void runSearch(query())}
          class="items-center justify-center rounded-xl bg-emerald-600 px-4 active:bg-emerald-700 dark:bg-emerald-500"
          style={{ height: 42 }}
        >
          <Text class="text-sm font-semibold text-white">
            {searching() ? "搜索中" : "搜索"}
          </Text>
        </View>
      </View>
      <If when={error()}>
        <ErrorBanner message={error()} onRetry={() => void runSearch(query())} />
      </If>
      <If when={searching() && results().length === 0}>
        <LoadingHint text="正在搜索影视信息…" />
      </If>
      <Scroll
        style={{ flex: 1 }}
        contentStyle={{ paddingBottom: 24 }}
        keyboardDismissMode="on-drag"
      >
        <If
          when={!searched() && !searching()}
          else={null}
        >
          <View class="mx-5 rounded-2xl border border-dashed border-zinc-300 bg-white px-4 py-5 dark:border-zinc-700 dark:bg-zinc-900">
            <Text class="text-sm font-semibold text-zinc-800 dark:text-zinc-100">
              怎么用
            </Text>
            <Text class="pt-1 text-xs leading-5 text-zinc-500 dark:text-zinc-400">
              输入片名搜索，选择电影或具体季数后点击「添加订阅」。添加成功后，MoviePilot 会自动寻找资源并下载入库。
            </Text>
            <View class="flex-row flex-wrap gap-2 pt-3">
              <Chip
                label="三体"
                onPress={() => {
                  query.set("三体");
                  void runSearch("三体");
                }}
              />
              <Chip
                label="沙丘"
                onPress={() => {
                  query.set("沙丘");
                  void runSearch("沙丘");
                }}
              />
              <Chip
                label="繁花"
                onPress={() => {
                  query.set("繁花");
                  void runSearch("繁花");
                }}
              />
            </View>
          </View>
        </If>
        <If
          when={searched() && !searching() && results().length === 0 && !error()}
          else={null}
        >
          <EmptyState
            icon="🔎"
            title={`没有找到「${lastKeyword()}」`}
            hint="试试完整片名、英文名，或换一个关键词。"
          />
        </If>
        <Each of={results()}>
          {(item) => <SearchResultCard token={props.token} item={item()} />}
        </Each>
      </Scroll>
    </View>
  );
}
