import { defineConfig } from "astro/config"
import starlight from "@astrojs/starlight"
import { githubUrl, syncContent } from "./src/sync-content"

export default defineConfig({
  integrations: [
    syncContent(),
    starlight({
      title: "R2C2",
      description: "Rust + React, Cloudflare + Claude.",
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: githubUrl,
        },
      ],
      editLink: {
        baseUrl: `${githubUrl}/edit/master/apps/docs/`,
      },
      customCss: ["@fontsource-variable/inter", "./src/styles/custom.css"],
      sidebar: [
        { label: "Guides", items: [{ autogenerate: { directory: "guides" } }] },
        {
          label: "Roadmap",
          items: [
            { label: "Up next", link: "/roadmap/" },
            { label: "Completed", link: "/roadmap/completed/" },
            { label: "Won't do", link: "/roadmap/wont-do/" },
          ],
        },
        {
          label: "Plans",
          collapsed: true,
          items: [{ autogenerate: { directory: "plans" } }],
        },
        {
          label: "Decisions",
          collapsed: true,
          items: [{ autogenerate: { directory: "decisions" } }],
        },
      ],
    }),
  ],
})
