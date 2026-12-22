// The settings process exits when the window closes. GTK never loads in the
// daemon.
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>

enum { START_STOP = 1, TOGGLE, APPLY_VOLUME, PLAY, RELOAD, REPORT };
static char *binary;
static GtkWidget *dialog, *status, *toggle, *start_stop, *volume, *apply,
    *preview, *reload;
static gboolean running;

static char *request(char *command, char *value, gboolean quiet) {
  char *args[] = {binary, command, value, NULL};
  char *output = NULL;
  char *error = NULL;
  int code;
  GError *failure = NULL;
  gboolean ok = g_spawn_sync(NULL, args, NULL, 0, NULL, NULL, &output, &error,
                             &code, &failure);
  if (!ok || code) {
    if (!quiet) {
      GtkWidget *message = gtk_message_dialog_new(
          GTK_WINDOW(dialog), GTK_DIALOG_MODAL, GTK_MESSAGE_ERROR,
          GTK_BUTTONS_CLOSE, "%s", failure ? failure->message : error);
      gtk_dialog_run(GTK_DIALOG(message));
      gtk_widget_destroy(message);
    }
    g_clear_pointer(&output, g_free);
  }
  g_clear_error(&failure);
  g_free(error);
  return output;
}

static void diagnostics(void) {
  g_autofree char *text = request("report", NULL, FALSE);
  if (!text)
    return;
  GtkWidget *report = gtk_message_dialog_new(
      GTK_WINDOW(dialog), GTK_DIALOG_MODAL, GTK_MESSAGE_INFO, GTK_BUTTONS_CLOSE,
      "SonicDesk diagnostics");
  gtk_message_dialog_format_secondary_text(GTK_MESSAGE_DIALOG(report), "%s",
                                           text);
  gtk_dialog_add_button(GTK_DIALOG(report), "Copy report", GTK_RESPONSE_APPLY);
  if (gtk_dialog_run(GTK_DIALOG(report)) == GTK_RESPONSE_APPLY) {
    GtkClipboard *clipboard = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    gtk_clipboard_set_text(clipboard, text, -1);
    gtk_clipboard_store(clipboard);
  }
  gtk_widget_destroy(report);
}

static void refresh(void) {
  g_autofree char *text = request("status", NULL, TRUE);
  char state[6];
  int percent = 0;
  running =
      text && sscanf(text, "enabled=%5s volume=%d%%", state, &percent) == 2;
  gboolean enabled = running && g_str_equal(state, "true");
  gtk_label_set_text(GTK_LABEL(status),
                     !running ? "SonicDesk is stopped"
                     : strstr(text, "audio=unavailable") ? "Audio unavailable"
                     : strstr(text, "hyprland=true") ? "Hyprland connected"
                                                     : "Waiting for Hyprland");
  gtk_button_set_label(GTK_BUTTON(start_stop), running ? "Stop" : "Start");
  gtk_button_set_label(GTK_BUTTON(toggle), enabled ? "Mute" : "Enable sound");
  gtk_range_set_value(GTK_RANGE(volume), percent);
  gtk_widget_set_sensitive(volume, running);
  gtk_widget_set_sensitive(toggle, running);
  gtk_widget_set_sensitive(preview, enabled && percent);
  gtk_widget_set_sensitive(apply, running);
  gtk_widget_set_sensitive(reload, running);
}

static void start(void) {
  char *args[] = {binary, "start", NULL};
  GError *error = NULL;
  if (g_spawn_async(NULL, args, NULL, G_SPAWN_STDOUT_TO_DEV_NULL, NULL, NULL,
                    NULL, &error)) {
    for (int i = 0; i < 20; i++) {
      g_usleep(15000);
      g_autofree char *text = request("status", NULL, TRUE);
      if (text)
        return;
    }
  }
  GtkWidget *message = gtk_message_dialog_new(
      GTK_WINDOW(dialog), GTK_DIALOG_MODAL, GTK_MESSAGE_ERROR,
      GTK_BUTTONS_CLOSE, "%s",
      error ? error->message
            : "Startup failed. Check Diagnostics and config.toml.");
  gtk_dialog_run(GTK_DIALOG(message));
  gtk_widget_destroy(message);
  g_clear_error(&error);
}

static void respond(GtkButton *button, gpointer data) {
  (void)button;
  gtk_dialog_response(GTK_DIALOG(dialog), GPOINTER_TO_INT(data));
}

static GtkWidget *button(GtkGrid *grid, const char *title, int action, int col,
                         int row) {
  GtkWidget *widget = gtk_button_new_with_label(title);
  gtk_grid_attach(grid, widget, col, row, 1, 1);
  g_signal_connect(widget, "clicked", G_CALLBACK(respond),
                   GINT_TO_POINTER(action));
  return widget;
}

int main(int argc, char **argv) {
  gtk_init(&argc, &argv);
  g_autofree char *path = g_file_read_link("/proc/self/exe", NULL);
  if (!path)
    return 1;
  g_autofree char *dir = g_path_get_dirname(path);
  binary = g_build_filename(dir, "sonicdesk", NULL);
  dialog = gtk_dialog_new_with_buttons("SonicDesk", NULL, 0, "_Close",
                                       GTK_RESPONSE_CLOSE, NULL);
  gtk_window_set_resizable(GTK_WINDOW(dialog), FALSE);
  GtkGrid *grid = GTK_GRID(gtk_grid_new());
  gtk_container_set_border_width(GTK_CONTAINER(grid), 18);
  gtk_grid_set_column_spacing(grid, 12);
  gtk_grid_set_row_spacing(grid, 12);
  gtk_container_add(
      GTK_CONTAINER(gtk_dialog_get_content_area(GTK_DIALOG(dialog))),
      GTK_WIDGET(grid));
  status = gtk_label_new(NULL);
  gtk_widget_set_halign(status, GTK_ALIGN_START);
  gtk_grid_attach(grid, status, 0, 0, 2, 1);
  start_stop = button(grid, "Start", START_STOP, 2, 0);
  GtkWidget *label = gtk_label_new_with_mnemonic("_Volume (%)");
  gtk_grid_attach(grid, label, 0, 1, 1, 1);
  volume = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, 0, 100, 1);
  gtk_label_set_mnemonic_widget(GTK_LABEL(label), volume);
  gtk_widget_set_size_request(volume, 165, -1);
  gtk_grid_attach(grid, volume, 1, 1, 1, 1);
  apply = button(grid, "Apply", APPLY_VOLUME, 2, 1);
  toggle = button(grid, "Mute", TOGGLE, 0, 2);
  gtk_widget_set_size_request(toggle, 140, -1);
  preview = button(grid, "Preview", PLAY, 1, 2);
  reload = button(grid, "Reload", RELOAD, 2, 2);
  gtk_dialog_add_button(GTK_DIALOG(dialog), "_Diagnostics", REPORT);
  refresh();
  gtk_widget_show_all(dialog);
  for (;;) {
    int action = gtk_dialog_run(GTK_DIALOG(dialog));
    if (action < 0)
      break;
    char percent[8];
    switch (action) {
    case START_STOP:
      if (running)
        g_free(request("stop", NULL, FALSE));
      else
        start();
      break;
    case TOGGLE:
      g_free(request("toggle", NULL, FALSE));
      break;
    case APPLY_VOLUME:
      snprintf(percent, sizeof(percent), "%.0f",
               gtk_range_get_value(GTK_RANGE(volume)));
      g_free(request("volume", percent, FALSE));
      break;
    case PLAY:
      g_free(request("test", "window_opened", FALSE));
      break;
    case RELOAD:
      g_free(request("reload", NULL, FALSE));
      break;
    case REPORT:
      diagnostics();
      break;
    }
    refresh();
  }
  gtk_widget_destroy(dialog);
  g_free(binary);
  return 0;
}
