// Notification center, channels and delivery settings (`/api/v1/notifications`).
import { request } from "./client";
import type { ChannelDto } from "./generated/ChannelDto";
import type { ChannelPatchDto } from "./generated/ChannelPatchDto";
import type { DeliveryDto } from "./generated/DeliveryDto";
import type { DeliveryInputDto } from "./generated/DeliveryInputDto";
import type { NewChannelDto } from "./generated/NewChannelDto";
import type { NotificationPageDto } from "./generated/NotificationPageDto";

const BASE = "/v1/notifications";

/** Typed calls of the notifications feature. */
export const notificationsApi = {
  list: (limit = 50) => request<NotificationPageDto>("GET", `${BASE}?limit=${limit}`),
  markRead: (id: number) => request<void>("POST", `${BASE}/${id}/read`),
  markAllRead: () => request<void>("POST", `${BASE}/read`),
  remove: (id: number) => request<void>("DELETE", `${BASE}/${id}`),
  clear: () => request<void>("DELETE", BASE),
  channels: () => request<ChannelDto[]>("GET", `${BASE}/channels`),
  addChannel: (body: NewChannelDto) => request<ChannelDto>("POST", `${BASE}/channels`, body),
  updateChannel: (id: number, body: ChannelPatchDto) => request<ChannelDto>("PATCH", `${BASE}/channels/${id}`, body),
  removeChannel: (id: number) => request<void>("DELETE", `${BASE}/channels/${id}`),
  testChannel: (id: number) => request<void>("POST", `${BASE}/channels/${id}/test`),
  delivery: () => request<DeliveryDto>("GET", `${BASE}/delivery`),
  saveDelivery: (body: DeliveryInputDto) => request<DeliveryDto>("PUT", `${BASE}/delivery`, body),
};
