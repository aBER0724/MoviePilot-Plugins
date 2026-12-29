import { Image, Scroll, Text, View, computed, signal } from "nsh";
import { Input } from "nsh/base";
import {
  fetchEmbyItems,
  fetchEmbyLibraries,
  fetchEmbyLatest,
  searchEmby,
  type EmbyCard,
  type EmbyServer,
} from "./api";
import {
  Chip,
  EmptyState,
  ErrorBanner,
  LoadingHint,
  PageHeader,
} from "./ui";

function EmbyGridCard(props: { item: EmbyCard }) {
  const item = () => props.item;
  const meta = () => {
    const parts: string[] = [];
    if (item().year) parts.push(item().year);
    if (item().type) parts.push(item().type);
    if (item().season_number) parts.push(`S${item().season_number}`);
    if (item().episode_number) parts.push(`E${item().episode_number}`);
    return parts.join(" · ");
  };
  return (
    <View style={{ width: "48%" }} class="gap-2">
      <View
        class="overflow-hidden bg-zinc-200 dark:bg-zinc-800"
        style={{ width: "100%", aspectRatio: 2 / 3, borderRadius: 14 }}
      >
        <If
          when={item().image}
          else={
            <View class="flex-1 items-center justify-center px-3">
              <Text class="text-center text-xs text-zinc-500 dark:text-zinc-400">
                {item().title}
              </Text>
            </View>
          }
        >
          <Image
            src={item().image ?? ""}
            style={{ width: "100%", height: "100%", objectFit: "cover" }}
          />
        </If>
      </View>
      <View class="gap-0.5">
        <Text
          class="line-clamp-2 text-sm font-semibold leading-5 text-zinc-900 dark:text-zinc-50"
        >
          {item().title}
        </Text>
        <If when={meta()}>
          <Text class="text-xs text-zinc-500 dark:text-zinc-400">
            {meta()}
          </Text>
        </If>
        <If when={item().played_percentage && item().played_percentage! > 0}>
          <Text class="text-xs font-medium text-emerald-600 dark:text-emerald-400">
            已看 {Math.round(item().played_percentage ?? 0)}%
          </Text>
        </If>
      </View>
    </View>
  );
}

export function EmbyScreen(props: { token: string }) {
  const servers = signal<EmbyServer[]>([]);
  const selectedServer = signal("");
  const selectedLibrary = signal("latest");
  const items = signal<EmbyCard[]>([]);
  const loading = signal(true);
  const refreshing = signal(false);
  const error = signal("");
  const query = signal("");
  const searchMode = signal(false);
  const searchKeyword = signal("");
  const searching = signal(false);
  const loadedLibraries = signal(false);

  const currentLibraries = computed(() => {
    const server = servers().find((item) => item.name === selectedServer());
    return server ? server.libraries : [];
  });
  const currentLibraryName = computed(() => {
    if (selectedLibrary() === "latest") return "最近入库";
    const library = currentLibraries().find((item) => item.id === selectedLibrary());
    return library ? library.name : "媒体库";
  });

  async function loadContent(server: string, libraryId: string) {
    searchMode.set(false);
    loading.set(true);
    error.set("");
    try {
      if (libraryId === "latest") {
        const result = await fetchEmbyLatest(props.token, server, 24);
        items.set(result.items ?? []);
      } else {
        const result = await fetchEmbyItems(props.token, server, libraryId, 0, 30);
        items.set(result.items ?? []);
      }
    } catch (err) {
      error.set(err instanceof Error ? err.message : "读取媒体库失败");
      items.set([]);
    } finally {
      loading.set(false);
    }
  }

  async function loadInitial() {
    loading.set(true);
    error.set("");
    try {
      const result = await fetchEmbyLibraries(props.token);
      const list = result.servers ?? [];
      servers.set(list);
      loadedLibraries.set(true);
      const names = list.map((item) => item.name);
      const previous = selectedServer();
      const nextServer = previous && names.includes(previous) ? previous : names[0] ?? "";
      selectedServer.set(nextServer);
      if (!nextServer) {
        items.set([]);
        loading.set(false);
        return;
      }
      const previousLibrary = selectedLibrary();
      const server = list.find((item) => item.name === nextServer);
      const libraryIds = (server?.libraries ?? []).map((item) => item.id);
      const nextLibrary =
        previousLibrary === "latest" || libraryIds.includes(previousLibrary)
          ? previousLibrary
          : "latest";
      selectedLibrary.set(nextLibrary);
      await loadContent(nextServer, nextLibrary);
    } catch (err) {
      error.set(err instanceof Error ? err.message : "读取媒体库失败");
      loading.set(false);
    }
  }

  async function refresh() {
    refreshing.set(true);
    if (searchMode() && searchKeyword()) {
      await runSearch(searchKeyword(), true);
    } else if (!loadedLibraries()) {
      await loadInitial();
    } else if (selectedServer()) {
      await loadContent(selectedServer(), selectedLibrary());
    } else {
      await loadInitial();
    }
    refreshing.set(false);
  }

  async function runSearch(keyword: string, keepSearchMode = false) {
    const text = keyword.trim();
    if (!text) {
      return;
    }
    searching.set(true);
    loading.set(true);
    error.set("");
    try {
      const result = await searchEmby(
        props.token,
        text,
        selectedServer() || undefined,
      );
      items.set(result.items ?? []);
      searchMode.set(true);
      searchKeyword.set(text);
    } catch (err) {
      error.set(err instanceof Error ? err.message : "搜索媒体库失败");
      items.set([]);
    } finally {
      searching.set(false);
      loading.set(false);
      if (keepSearchMode) {
        refreshing.set(false);
      }
    }
  }

  function clearSearch() {
    query.set("");
    searchKeyword.set("");
    searchMode.set(false);
    if (selectedServer()) {
      void loadContent(selectedServer(), selectedLibrary());
    }
  }

  function pickServer(name: string) {
    if (name === selectedServer() && !searchMode()) {
      return;
    }
    selectedServer.set(name);
    selectedLibrary.set("latest");
    query.set("");
    searchKeyword.set("");
    void loadContent(name, "latest");
  }

  function pickLibrary(libraryId: string) {
    selectedLibrary.set(libraryId);
    query.set("");
    searchKeyword.set("");
    void loadContent(selectedServer(), libraryId);
  }

  void loadInitial();

  return (
    <View class="flex-1">
      <PageHeader
        title="媒体库"
        subtitle={
          searchMode()
            ? `“${searchKeyword()}”的搜索结果`
            : selectedServer()
              ? `${selectedServer()} · ${currentLibraryName()}`
              : "Emby 资源"
        }
        trailing={
          <View
            role="button"
            onPress={() => void refresh()}
            class="rounded-lg px-2 py-1 active:opacity-60"
          >
            <Text class="text-sm font-medium text-emerald-600 dark:text-emerald-400">
              刷新
            </Text>
          </View>
        }
      />

      <View class="mx-5 mb-3 flex-row items-center gap-2">
        <Input
          value={query()}
          onChange={({ value }) => query.set(value)}
          onSubmit={({ text }) => {
            query.set(text);
            void runSearch(text);
          }}
          placeholder="搜索 Emby 媒体库"
          returnKeyType="search"
          autoCorrect={false}
          class="flex-1 rounded-xl border border-zinc-200 bg-white px-3 text-sm text-zinc-900 placeholder:text-zinc-400 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
          style={{ height: 42 }}
        />
        <View
          role="button"
          testID="emby-search-button"
          onPress={() => {
            if (searchMode() && !query().trim()) {
              clearSearch();
            } else {
              void runSearch(query());
            }
          }}
          class="items-center justify-center rounded-xl bg-emerald-600 px-4 active:bg-emerald-700 dark:bg-emerald-500"
          style={{ height: 42 }}
        >
          <Text class="text-sm font-semibold text-white">
            {searchMode() && !query().trim() ? "清除" : searching() ? "搜索中" : "搜索"}
          </Text>
        </View>
      </View>

      <If when={servers().length > 1}>
        <View class="flex-row flex-wrap gap-2 px-5 pb-2">
          <Each of={servers()}>
            {(server) => (
              <Chip
                label={server().name}
                active={selectedServer() === server().name}
                onPress={() => pickServer(server().name)}
              />
            )}
          </Each>
        </View>
      </If>

      <If when={currentLibraries().length > 0}>
        <View class="flex-row flex-wrap gap-2 px-5 pb-3">
          <Chip
            label="最近入库"
            active={!searchMode() && selectedLibrary() === "latest"}
            onPress={() => pickLibrary("latest")}
          />
          <Each of={currentLibraries()}>
            {(library) => (
              <Chip
                label={
                  typeof library().item_count === "number"
                    ? `${library().name} · ${library().item_count}`
                    : library().name
                }
                active={
                  !searchMode() && selectedLibrary() === library().id
                }
                onPress={() => pickLibrary(library().id)}
              />
            )}
          </Each>
        </View>
      </If>

      <If when={error()}>
        <ErrorBanner message={error()} onRetry={() => void refresh()} />
      </If>

      <If when={loading() && items().length === 0}>
        <LoadingHint
          text={searching() ? "正在搜索媒体库…" : "正在读取媒体库…"}
        />
      </If>

      <Scroll
        style={{ flex: 1 }}
        refreshing={refreshing()}
        onRefresh={() => void refresh()}
        contentStyle={{ paddingHorizontal: 20, paddingBottom: 28 }}
      >
        <If
          when={!loading() && items().length === 0 && !error()}
          else={null}
        >
          <If
            when={!loadedLibraries() || servers().length === 0}
            else={
              <EmptyState
                icon={searchMode() ? "🔎" : "📭"}
                title={searchMode() ? "没有找到匹配资源" : "媒体库还是空的"}
                hint={
                  searchMode()
                    ? "换一个关键词试试，或清除搜索查看最近入库。"
                    : "在 MoviePilot 中配置并启用 Emby 媒体服务器后，这里会展示媒体库内容。"
                }
                actionLabel={searchMode() ? "清除搜索" : undefined}
                onAction={searchMode() ? clearSearch : undefined}
              />
            }
          >
            <EmptyState
              icon="📡"
              title="没有发现 Emby 服务器"
              hint="请先在 MoviePilot 中配置并启用 Emby 媒体服务器，然后下拉刷新。"
            />
          </If>
        </If>
        <View class="flex-row flex-wrap justify-between gap-y-4">
          <Each of={items()}>
            {(item) => <EmbyGridCard item={item()} />}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}
