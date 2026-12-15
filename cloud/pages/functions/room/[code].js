/** Room connections (WebSocket) go on to the rooms worker, which holds the rooms. */
export const onRequest = ({ request, env }) => env.ROOMS_WORKER.fetch(request);
