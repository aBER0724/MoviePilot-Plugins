import { Image, Text, View } from "nsh";
import type { JSX } from "nsh";

export function PageHeader(props: {
  title: string;
  subtitle?: string;
  trailing?: JSX.Element;
}) {
  return (
    <View class="flex-row items-end justify-between gap-3 px-5 pt-4 pb-3">
      <View class="flex-1 gap-1">
        <Text class="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50">
          {props.title}
        </Text>
        <If when={props.subtitle}>
          <Text class="text-sm text-zinc-500 dark:text-zinc-400">
            {props.subtitle}
          </Text>
        </If>
      </View>
      {props.trailing}
    </View>
  );
}

export function ActionButton(props: {
  label: string;
  onPress: () => void;
  busy?: boolean;
  disabled?: boolean;
  tone?: "primary" | "secondary" | "danger";
}) {
  const tone = props.tone ?? "primary";
  const classes =
    tone === "secondary"
      ? "flex-row items-center justify-center rounded-xl border border-zinc-200 bg-white px-4 py-3 active:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:active:bg-zinc-800"
      : tone === "danger"
        ? "flex-row items-center justify-center rounded-xl border border-red-200 bg-red-50 px-4 py-3 active:bg-red-100 dark:border-red-900/60 dark:bg-red-950/30 dark:active:bg-red-950/50"
        : "flex-row items-center justify-center rounded-xl bg-emerald-600 px-4 py-3 active:bg-emerald-700 dark:bg-emerald-500 dark:active:bg-emerald-600";
  const textClass =
    tone === "secondary"
      ? "text-sm font-semibold text-zinc-800 dark:text-zinc-100"
      : tone === "danger"
        ? "text-sm font-semibold text-red-700 dark:text-red-300"
        : "text-sm font-semibold text-white";
  return (
    <View
      role="button"
      onPress={() => {
        if (!props.busy && !props.disabled) {
          props.onPress();
        }
      }}
      class={classes}
      style={{ opacity: props.busy || props.disabled ? 0.5 : 1 }}
    >
      <Text class={textClass}>
        {props.busy ? "处理中…" : props.label}
      </Text>
    </View>
  );
}

export function Chip(props: {
  label: string;
  active?: boolean;
  onPress?: () => void;
}) {
  return (
    <View
      role="button"
      onPress={props.onPress}
      class={
        props.active
          ? "rounded-full bg-emerald-600 px-3 py-1.5 active:opacity-80 dark:bg-emerald-500"
          : "rounded-full border border-zinc-200 bg-white px-3 py-1.5 active:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:active:bg-zinc-800"
      }
    >
      <Text
        class={
          props.active
            ? "text-xs font-semibold text-white"
            : "text-xs font-medium text-zinc-600 dark:text-zinc-300"
        }
      >
        {props.label}
      </Text>
    </View>
  );
}

export function Poster(props: {
  src?: string | null;
  width: number;
  height: number;
  radius?: number;
}) {
  const radius = props.radius ?? 14;
  return (
    <View
      class="overflow-hidden bg-zinc-200 dark:bg-zinc-800"
      style={{
        width: props.width,
        height: props.height,
        borderRadius: radius,
      }}
    >
      <If
        when={props.src}
        else={
          <View class="flex-1 items-center justify-center">
            <Text class="text-2xl">🎬</Text>
          </View>
        }
      >
        <Image
          src={props.src ?? ""}
          style={{
            width: props.width,
            height: props.height,
            objectFit: "cover",
          }}
        />
      </If>
    </View>
  );
}

export function ErrorBanner(props: {
  message: string;
  onRetry?: () => void;
}) {
  return (
    <View class="mx-5 mb-3 flex-row items-center gap-3 rounded-xl border border-red-200 bg-red-50 px-4 py-3 dark:border-red-900/60 dark:bg-red-950/40">
      <Text class="flex-1 text-sm text-red-700 dark:text-red-300">
        {props.message}
      </Text>
      <If when={props.onRetry}>
        <View
          role="button"
          onPress={props.onRetry}
          class="rounded-lg px-2 py-1 active:opacity-60"
        >
          <Text class="text-sm font-semibold text-red-700 dark:text-red-300">
            重试
          </Text>
        </View>
      </If>
    </View>
  );
}

export function EmptyState(props: {
  icon: string;
  title: string;
  hint: string;
  actionLabel?: string;
  onAction?: () => void;
}) {
  return (
    <View class="items-center gap-2 px-8 py-16">
      <Text class="text-4xl">{props.icon}</Text>
      <Text class="pt-1 text-base font-semibold text-zinc-800 dark:text-zinc-100">
        {props.title}
      </Text>
      <Text class="text-center text-sm text-zinc-500 dark:text-zinc-400">
        {props.hint}
      </Text>
      <If when={props.actionLabel && props.onAction}>
        <View class="pt-2">
          <ActionButton
            label={props.actionLabel ?? ""}
            onPress={props.onAction ?? (() => {})}
          />
        </View>
      </If>
    </View>
  );
}

export function LoadingHint(props: { text?: string }) {
  return (
    <View class="items-center py-10">
      <Text class="text-sm text-zinc-500 dark:text-zinc-400">
        {props.text ?? "加载中…"}
      </Text>
    </View>
  );
}
