import { request } from "../../api.js";

/* The YNAB sync runs on the backend; these calls read its status and start it.
   `request` throws an ApiError that carries the server text. */

/** The sync status, or null when the server offers no sync to this user (404). */
export async function getSyncStatus() {
  try {
    return await request("GET", "/sync/ynab");
  } catch (error) {
    if (error.status === 404) return null;
    throw error;
  }
}

/** Run one sync and return its report. `replace: true` deletes the budget first. */
export async function runSync({ replace }) {
  return request("POST", "/sync/ynab", { replace });
}
