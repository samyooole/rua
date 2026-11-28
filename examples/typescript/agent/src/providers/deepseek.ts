import type { RobotToolResult } from "hebbian-rua";
import OpenAI from "openai";
import type {
  ChatCompletion,
  ChatCompletionAssistantMessageParam,
  ChatCompletionContentPart,
  ChatCompletionMessage,
  ChatCompletionMessageParam,
  ChatCompletionTool,
} from "openai/resources/chat/completions/completions";
import { PendingModelImages } from "../model-inputs.js";
import { DeepSeekResponseError } from "./errors.js";
import {
  type ConversationSettings,
  encodedJpeg,
  type ModelConversation,
  type ModelRefusal,
  type ModelTurn,
  type Observation,
  observationImages,
  PROVIDER_MAX_RETRIES,
  PROVIDER_TIMEOUT_MILLISECONDS,
  parsedJsonArguments,
  type TokenUsage,
} from "./types.js";

// CONSTRAINT: DeepSeek serves an OpenAI-compatible Chat Completions API at this base URL.
const DEEPSEEK_BASE_URL = "https://api.deepseek.com";

function baseUrl(): string {
  return process.env["DEEPSEEK_BASE_URL"] ?? DEEPSEEK_BASE_URL;
}

type DeepSeekMessage = ChatCompletionMessage & {
  reasoning_content?: string | null;
};

export function deepseekUsage(response: ChatCompletion): TokenUsage | null {
  const { usage } = response;
  if (!usage) return null;
  return {
    model: response.model,
    inputTokens: usage.prompt_tokens,
    cachedInputTokens: usage.prompt_tokens_details?.cached_tokens ?? 0,
    outputTokens: usage.completion_tokens,
    reasoningTokens: usage.completion_tokens_details?.reasoning_tokens ?? 0,
    cacheWriteTokens: usage.prompt_tokens_details?.cache_write_tokens ?? 0,
  };
}

export function deepseekTurn(
  response: ChatCompletion,
): ModelTurn | ModelRefusal {
  const choice = response.choices[0];
  if (choice === undefined)
    throw new DeepSeekResponseError("DeepSeek returned no choices");
  const usage = deepseekUsage(response);
  if (choice.finish_reason === "content_filter")
    throw new DeepSeekResponseError("DeepSeek filtered the response");
  const { message } = choice;
  const toolCalls = (message.tool_calls ?? []).flatMap((call) =>
    call.type === "function"
      ? [
          {
            id: call.id,
            name: call.function.name,
            arguments: parsedJsonArguments(call.function.arguments),
          },
        ]
      : [],
  );
  if (message.refusal && toolCalls.length === 0)
    return { kind: "refusal", usage };
  const reasoning = (message as DeepSeekMessage).reasoning_content;
  return {
    kind: "turn",
    toolCalls,
    reasoningSummaries: reasoning ? [reasoning] : [],
    usage,
  };
}

function observationContent(
  observation: Observation,
): string | ChatCompletionContentPart[] {
  const images = observationImages(observation);
  if (images.length === 0) return observation.text;
  return [
    ...images.flatMap(({ label, jpeg }): ChatCompletionContentPart[] => [
      { type: "text", text: label },
      {
        type: "image_url",
        image_url: {
          url: `data:image/jpeg;base64,${encodedJpeg(jpeg)}`,
        },
      },
    ]),
    { type: "text", text: observation.text },
  ];
}

function observationMessage(
  observation: Observation,
): ChatCompletionMessageParam {
  return { role: "user", content: observationContent(observation) };
}

function assistantMessage(
  message: ChatCompletionMessage,
): ChatCompletionMessageParam {
  const reasoning = (message as DeepSeekMessage).reasoning_content;
  return {
    role: "assistant",
    content: message.content,
    ...(message.tool_calls === undefined
      ? {}
      : { tool_calls: message.tool_calls }),
    ...(reasoning ? { reasoning_content: reasoning } : {}),
  } as ChatCompletionAssistantMessageParam;
}

export class DeepSeekConversation implements ModelConversation {
  private readonly modelInputs = new PendingModelImages();
  private readonly client: OpenAI;
  private readonly settings: ConversationSettings;
  private readonly tools: ChatCompletionTool[];
  private readonly messages: ChatCompletionMessageParam[];

  constructor(settings: ConversationSettings, client?: OpenAI) {
    this.client =
      client ??
      new OpenAI({
        apiKey: settings.apiKey,
        baseURL: baseUrl(),
        maxRetries: PROVIDER_MAX_RETRIES,
        timeout: PROVIDER_TIMEOUT_MILLISECONDS,
      });
    this.settings = settings;
    this.tools = settings.tools.map((tool) => ({
      type: "function",
      function: {
        name: tool.name,
        description: tool.description,
        parameters: tool.parametersSchema,
      },
    }));
    this.modelInputs.add(settings.firstObservation.cameras);
    this.messages = [
      { role: "system", content: settings.systemPrompt },
      observationMessage(settings.firstObservation),
    ];
  }

  async nextTurn(signal?: AbortSignal): Promise<ModelTurn | ModelRefusal> {
    await this.modelInputs.save();
    const response = await this.client.chat.completions.create(
      {
        model: this.settings.model,
        messages: this.messages,
        tools: this.tools,
      },
      { signal },
    );
    const choice = response.choices[0];
    if (choice !== undefined)
      this.messages.push(assistantMessage(choice.message));
    return deepseekTurn(response);
  }

  addToolResults(results: RobotToolResult[], observation?: Observation): void {
    for (const result of results)
      this.messages.push({
        role: "tool",
        tool_call_id: result.call.id,
        content: result.text,
      });
    for (const result of results) {
      if (result.cameras && Object.keys(result.cameras).length > 0)
        this.addObservation(
          {
            text: `Images requested by tool call ${result.call.id}.\n${result.text}`,
            cameras: result.cameras,
          },
          result.call.id,
        );
    }
    if (observation) this.addObservation(observation);
  }

  addObservation(observation: Observation, toolCallId?: string): void {
    this.modelInputs.add(observation.cameras, toolCallId);
    this.messages.push(observationMessage(observation));
  }
}
