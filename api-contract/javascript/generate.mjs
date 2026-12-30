// Writes cases.json: what the JavaScript library answers for the holidays, the business days and
// the list of banks, with more dates, states and options than the contract:
//
//     git clone https://github.com/brazilian-utils/javascript /tmp/javascript
//     npx tsx api-contract/javascript/generate.mjs /tmp/javascript
//
// The cases are always the same for the same version of the library.

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

process.env.TZ = "UTC";

const checkout = process.argv[2];
if (!checkout) {
	console.error("usage: npx tsx api-contract/javascript/generate.mjs <javascript checkout>");
	process.exit(1);
}

const {
	addBusinessDays,
	differenceInBusinessDays,
	getBanks,
	getHolidays,
	getStates,
	isBusinessDay,
	subBusinessDays,
} = await import(pathToFileURL(resolve(checkout, "src/index.ts")));

const day = (text) => {
	const [year, month, date] = text.split("-").map(Number);
	return new Date(year, month - 1, date);
};
const value = (text) => ({ $date: text });
const text = (date) =>
	date &&
	[date.getFullYear(), date.getMonth() + 1, date.getDate()]
		.map((part, i) => String(part).padStart(i === 0 ? 4 : 2, "0"))
		.join("-");

const functions = {};
const add = (id, args, returns) => {
	functions[id] ??= [];
	functions[id].push({
		id: `${id}#javascript-${functions[id].length + 1}`,
		args,
		expect: { returns },
	});
};

add("bank.list", [], getBanks());

const addHolidays = (options) =>
	add(
		"date.getHolidays",
		[options],
		getHolidays(options).map((holiday) => ({ ...holiday, date: text(holiday.date) })),
	);
// A year for each change in the national list, and the current list of each state.
for (const year of [1900, 1925, 1931, 1936, 1949, 1955, 1980, 1998, 2003, 2020, 2024]) {
	addHolidays({ year });
}
for (const { code } of getStates()) {
	addHolidays({ year: 2000, stateCode: code });
	addHolidays({ year: 2024, stateCode: code });
}

// Around the holidays, the weekends and the ends of the calendar, with every option.
const DAYS = [
	"1900-01-02",
	"2023-11-20",
	"2024-01-06",
	"2024-02-13",
	"2024-03-31",
	"2024-07-09",
	"2024-10-06",
	"2024-12-31",
	"2099-12-31",
	"2100-01-04",
];
const OPTIONS = [
	{},
	{ stateCode: "SP" },
	{ stateCode: " rj " },
	{ stateCode: "XX" },
	{ stateCode: "" },
	{ includeOptional: false },
	{ includeSaturday: true },
	{ stateCode: "RJ", includeOptional: false, includeSaturday: true },
];
const AMOUNTS = [0, 1, -1, 30];
for (const date of DAYS) {
	for (const options of OPTIONS) {
		add("date.isBusinessDay", [value(date), options], isBusinessDay(day(date), options));
		for (const amount of AMOUNTS) {
			const args = [value(date), amount, options];
			add("date.addBusinessDays", args, text(addBusinessDays(day(date), amount, options)));
			add("date.subBusinessDays", args, text(subBusinessDays(day(date), amount, options)));
		}
		for (const other of ["2024-01-01", "2024-07-10"]) {
			add(
				"date.differenceInBusinessDays",
				[value(date), value(other), options],
				differenceInBusinessDays(day(date), day(other), options),
			);
		}
	}
}

const { version } = JSON.parse(readFileSync(resolve(checkout, "package.json"), "utf8"));
const commit = execFileSync("git", ["-C", checkout, "rev-parse", "HEAD"], { encoding: "utf8" });
const file = resolve(import.meta.dirname, "cases.json");
const body = Object.entries(functions).map(([id, cases]) => {
	const lines = cases.map((item) => `\t\t\t\t${JSON.stringify(item)}`).join(",\n");
	return `\t\t{\n\t\t\t"id": ${JSON.stringify(id)},\n\t\t\t"cases": [\n${lines}\n\t\t\t]\n\t\t}`;
});
writeFileSync(
	file,
	`{\n\t"javascript": ${JSON.stringify({ version, commit: commit.trim() })},\n\t"functions": [\n${body.join(",\n")}\n\t]\n}\n`,
);
console.log(`${file}: ${Object.values(functions).flat().length} cases`);
