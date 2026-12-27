// Explicit language URLs always win. Only the root has this script.
{
  const requested = new URLSearchParams(location.search).get("lang");
  const supported = ["zh", "en", "ja", "ko"];
  const choice = [requested, ...(navigator.languages || [navigator.language])]
    .map(value => value?.toLowerCase().split("-")[0])
    .find(lang => supported.includes(lang)) || "en";
  if (choice !== "zh") location.replace("./" + choice + "/" + location.hash);
}
