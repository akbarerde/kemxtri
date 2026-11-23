import { createFileRoute } from "@tanstack/react-router"
import { IconCalendarEvent, IconSend, IconTicket } from "@tabler/icons-react"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"

export const Route = createFileRoute("/")({ component: HomePage })

const steps = [
  {
    icon: IconCalendarEvent,
    title: "Create your event",
    description: "Add the event name and dates once.",
  },
  {
    icon: IconTicket,
    title: "Choose your wristbands",
    description:
      "Pick categories and quantities, with QR codes and sequential numbers.",
  },
  {
    icon: IconSend,
    title: "Send your order",
    description: "We print your wristbands, ready for the gate.",
  },
]

/** Starter page for the organizer ordering portal (ordering comes later). */
function HomePage() {
  return (
    <main className="mx-auto flex min-h-svh max-w-5xl flex-col gap-12 px-6 py-12">
      <header className="flex items-center justify-between">
        <KemxtriLogo className="h-5 text-foreground" />
        <Badge variant="secondary">Coming soon</Badge>
      </header>

      <section className="flex max-w-2xl flex-col gap-4">
        <h1 className="font-heading text-4xl font-semibold tracking-tight">
          Order event wristbands online
        </h1>
        <p className="text-lg text-muted-foreground">
          Kemxtri for Organizers lets you order custom wristbands with QR codes
          and sequential numbers for your event.
        </p>
        <div>
          <Button disabled>Start an order</Button>
        </div>
      </section>

      <section className="grid gap-4 md:grid-cols-3">
        {steps.map(({ icon: Icon, title, description }) => (
          <Card key={title}>
            <CardHeader>
              <Icon className="size-5 text-muted-foreground" />
              <CardTitle>{title}</CardTitle>
              <CardDescription>{description}</CardDescription>
            </CardHeader>
          </Card>
        ))}
      </section>

      <footer className="mt-auto text-sm text-muted-foreground">
        © 2026 Kemxtri
      </footer>
    </main>
  )
}
