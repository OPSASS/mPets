/** The public room list lives in the rooms worker. */
export const onRequest = ({ request, env }) => env.ROOMS_WORKER.fetch(request);
